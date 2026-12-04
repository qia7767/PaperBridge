//! Input jobs stay off the UI thread. Each window has at most one OCR job and one latest pending image.
use base64::Engine;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    io::Cursor,
    sync::{Arc, LazyLock, Mutex},
};
use tauri::{Emitter, WebviewWindow};
struct Watch {
    window: String,
    hash: String,
    sequence: Option<u32>,
}
static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
struct ImageJob {
    ticket: u64,
    frame: Arc<crate::capture::Frame>,
    payload: Value,
}
#[derive(Default)]
struct Jobs {
    active: HashSet<String>,
    pending: HashMap<String, ImageJob>,
}
static JOBS: LazyLock<Mutex<Jobs>> = LazyLock::new(|| Mutex::new(Jobs::default()));
struct OcrImage {
    token: String,
    frame: Arc<crate::capture::Frame>,
}
static OCR_IMAGES: LazyLock<Mutex<HashMap<String, OcrImage>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static OCR_ENGINES: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
pub fn ocr_engine_for(id: &str, config: &Value) -> String {
    OCR_ENGINES
        .lock()
        .ok()
        .and_then(|m| m.get(id).cloned())
        .filter(|engine| crate::api_presets::ocr_exists(engine, config))
        .unwrap_or_else(|| {
            config["ocr_engine"]
                .as_str()
                .unwrap_or("RapidOCR")
                .to_owned()
        })
}
#[tauri::command]
pub async fn result_set_ocr_engine(window: WebviewWindow, engine: String) -> Result<(), String> {
    let id = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let config = crate::config::read()?;
        if !crate::result_windows::active(&id) || !crate::api_presets::ocr_exists(&engine, &config)
        {
            return Err("OCR 引擎无效".into());
        }
        OCR_ENGINES
            .lock()
            .map_err(|_| "图片状态锁定")?
            .insert(id.clone(), engine);
        crate::dynamic::ocr_engine_changed(&id);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
pub fn retain_ocr_image(id: &str, token: &str, frame: Arc<crate::capture::Frame>) {
    if let Ok(mut images) = OCR_IMAGES.lock() {
        if crate::result_windows::payload(id)
            .ok()
            .is_some_and(|p| p["ocr_image_token"] == token)
        {
            images.insert(
                id.into(),
                OcrImage {
                    token: token.into(),
                    frame,
                },
            );
        }
    }
}
fn interval() -> u64 {
    crate::config::read()
        .ok()
        .and_then(|v| v["clipboard_interval"].as_u64())
        .unwrap_or(500)
        .clamp(200, 10000)
}
fn editable(id: &str) -> Result<Value, String> {
    let p = crate::result_windows::payload(id)?;
    if p["mode"] == "dynamic" {
        return Err("实时翻译正在使用屏幕选区".into());
    }
    Ok(p)
}
fn input_patch(id: &str, options: &Value, image: bool, text: &str) -> Result<Value, String> {
    let current = editable(id)?;
    let c = crate::config::read()?;
    let engine = options["engine"]
        .as_str()
        .or(current["engine"].as_str())
        .unwrap_or("hymt");
    if current["mode"] == "ocr_only" {
        if !crate::api_presets::ocr_exists(engine, &c) {
            return Err("OCR 引擎不存在或不支持图片识别".into());
        }
    } else if !crate::api_presets::exists(engine, &c) {
        return Err("翻译引擎不存在".into());
    }
    let source = options["source"]
        .as_str()
        .or(current["source_code"].as_str())
        .unwrap_or("en");
    let target = options["target"]
        .as_str()
        .or(current["target_code"].as_str())
        .unwrap_or("zh");
    if !(source == "auto" || crate::providers::language_exists(source))
        || !crate::providers::language_exists(target)
    {
        return Err("语言选项无效".into());
    }
    let mut patch = json!({"source":text,"translated":"","source_code":source,"target_code":target,"engine":engine,"ocr_pending":image,"pending":!image&&current["mode"]!="ocr_only","error":null});
    if let Some(ocr) = options["ocr_engine"].as_str() {
        if !crate::api_presets::ocr_exists(ocr, &c) {
            return Err("OCR 引擎无效".into());
        }
        patch["ocr_engine"] = json!(ocr);
    }
    if current["mode"] != "ocr_only" {
        crate::result_options::apply_direction(&mut patch, &crate::result_options::current(id));
    }
    if let Some(revision) = options["client_revision"].as_u64() {
        patch["client_revision"] = json!(revision);
    }
    if let Some(request) = options["ocr_request_id"].as_u64() {
        patch["ocr_request_id"] = json!(request);
    }
    Ok(patch)
}
fn current(id: &str, ticket: u64) -> bool {
    crate::result_windows::payload(id)
        .ok()
        .is_some_and(|p| p["job_revision"].as_u64() == Some(ticket))
}
fn run_image(id: &str, job: ImageJob) {
    if !current(id, job.ticket) {
        return;
    }
    if job.payload["mode"] == "ocr_only"
        && !crate::result_windows::wait_for_presentation(id, job.ticket)
    {
        return;
    }
    let result = (|| {
        let c = crate::config::read()?;
        let source = job.payload["source_code"]
            .as_str()
            .filter(|s| *s != "auto")
            .unwrap_or_else(|| c["ocr_translate_source_language"].as_str().unwrap_or("en"));
        let selected_ocr = job.payload["ocr_engine"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| ocr_engine_for(id, &c));
        let value = crate::capture::recognize_for(
            &job.frame,
            if job.payload["mode"] == "ocr_only" {
                job.payload["engine"].as_str().unwrap_or("RapidOCR")
            } else {
                &selected_ocr
            },
            source,
            job.payload["target_code"].as_str().unwrap_or("zh"),
            Some(id),
        )?;
        let text = value["text"].as_str().unwrap_or("");
        if text.trim().is_empty() {
            return Err("图片中未识别到文字".to_string());
        }
        Ok(
            json!({"source":text,"translated":"","ocr_pending":false,"pending":job.payload["mode"]!="ocr_only","error":null}),
        )
    })();
    let patch = result.unwrap_or_else(|e| json!({"ocr_pending":false,"pending":false,"error":e}));
    let _ = crate::result_windows::update_at(id, Some(job.ticket), patch);
}
fn submit_image(
    id: &str,
    frame: Arc<crate::capture::Frame>,
    options: &Value,
    new_image: bool,
    expected_image: Option<&str>,
) -> Result<(), String> {
    let mut patch = input_patch(id, options, true, "")?;
    let token = (new_image && editable(id)?["mode"] == "ocr_only").then(crate::id);
    if let Some(token) = &token {
        patch["ocr_image_token"] = json!(token);
    }
    let (ticket, payload) =
        crate::result_windows::replace_input_for_image(id, patch, expected_image)?;
    if let Some(token) = &token {
        retain_ocr_image(id, token, frame.clone());
    }
    let mut jobs = JOBS.lock().map_err(|_| "识别队列锁定")?;
    jobs.pending.insert(
        id.into(),
        ImageJob {
            ticket,
            frame,
            payload,
        },
    );
    if jobs.active.insert(id.into()) {
        let id = id.to_string();
        std::thread::spawn(move || loop {
            let job = {
                let Ok(mut jobs) = JOBS.lock() else { return };
                match jobs.pending.remove(&id) {
                    Some(job) => job,
                    None => {
                        jobs.active.remove(&id);
                        return;
                    }
                }
            };
            run_image(&id, job);
        });
    }
    Ok(())
}
fn decode(data: &str) -> Result<crate::capture::Frame, String> {
    let encoded = data
        .strip_prefix("data:image/")
        .and_then(|s| s.split_once(";base64,"))
        .map(|(_, s)| s)
        .ok_or("图片格式无效")?;
    if encoded.len() > 48_000_000 {
        return Err("图片过大，请缩小图片后粘贴".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| "图片数据无效")?;
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(160_000_000);
    reader.limits(limits);
    let rgba = reader
        .decode()
        .map_err(|e| format!("无法读取图片：{e}"))?
        .into_rgba8();
    if (rgba.width() as u64) * (rgba.height() as u64) > 32_000_000 {
        return Err("图片过大，请缩小图片后粘贴".into());
    }
    Ok(crate::capture::Frame {
        x: 0,
        y: 0,
        width: rgba.width(),
        height: rgba.height(),
        pixels: rgba.into_raw(),
    })
}
pub fn image_text(data: &str, source: &str, target: &str) -> Result<String, String> {
    if (source != "auto" && !crate::providers::language_exists(source))
        || !crate::providers::language_exists(target)
    {
        return Err("语言选项无效".into());
    }
    let c = crate::config::read()?;
    let frame = decode(data)?;
    let source = if source == "auto" {
        c["ocr_translate_source_language"].as_str().unwrap_or("en")
    } else {
        source
    };
    let result = crate::capture::recognize(
        &frame,
        c["ocr_engine"].as_str().unwrap_or("RapidOCR"),
        source,
        target,
    )?;
    result["text"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or("图片中未识别到文字".into())
}
#[tauri::command]
pub async fn main_paste_image(
    window: WebviewWindow,
    data: String,
    source: String,
    target: String,
) -> Result<String, String> {
    if window.label() != "main" {
        return Err("无效窗口".into());
    }
    tauri::async_runtime::spawn_blocking(move || image_text(&data, &source, &target))
        .await
        .map_err(|e| e.to_string())?
}
pub fn paste(id: &str, data: &str, options: &Value) -> Result<(), String> {
    editable(id)?;
    submit_image(id, Arc::new(decode(data)?), options, true, None)
}
pub fn retry_ocr(id: &str, options: &Value) -> Result<(), String> {
    let current = editable(id)?;
    if current["mode"] != "ocr_only" {
        return Err("此窗口不是截图识字窗口".into());
    }
    if options["ocr_image_token"]
        .as_str()
        .is_some_and(|token| current["ocr_image_token"] != token)
    {
        return Err("截图已更新，本次重新识别已取消".into());
    }
    let frame = OCR_IMAGES
        .lock()
        .map_err(|_| "图片状态锁定")?
        .get(id)
        .filter(|image| current["ocr_image_token"] == image.token)
        .map(|image| image.frame.clone())
        .ok_or("该窗口没有保留的截图，请重新截图或粘贴图片")?;
    submit_image(
        id,
        frame,
        options,
        false,
        current["ocr_image_token"].as_str(),
    )
}
#[tauri::command]
pub async fn result_recognize_image(window: WebviewWindow, options: Value) -> Result<(), String> {
    let id = window.label().to_string();
    tauri::async_runtime::spawn_blocking(move || retry_ocr(&id, &options))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn result_paste_image(
    window: WebviewWindow,
    data: String,
    options: Value,
) -> Result<(), String> {
    let id = window.label().to_string();
    tauri::async_runtime::spawn_blocking(move || paste(&id, &data, &options))
        .await
        .map_err(|e| e.to_string())?
}
pub fn watch(id: &str, enabled: bool) -> Result<Value, String> {
    if enabled {
        let p = editable(id)?;
        if p["mode"] == "ocr_only" {
            return Err("请在翻译小窗中开启剪贴板监听".into());
        }
    }
    let mut slot = WATCH.lock().map_err(|_| "剪贴板监听锁定")?;
    if !enabled {
        crate::result_options::patch(id, &json!({"clipboard":false}));
        if slot.as_ref().is_some_and(|w| w.window == id) {
            *slot = None;
        }
        return Ok(json!({"enabled":false,"interval":interval()}));
    }
    let content = crate::clipboard::read()?;
    if let Some(previous) = slot.as_ref().filter(|w| w.window != id) {
        crate::result_options::patch(&previous.window, &json!({"clipboard":false}));
        if let Some(app) = crate::system::APP.get() {
            let _ = app.emit_to(
                &previous.window,
                "clipboard-watch-state",
                json!({"id":previous.window,"enabled":false}),
            );
        }
    }
    *slot = Some(Watch {
        window: id.into(),
        hash: content.fingerprint(),
        sequence: crate::clipboard::sequence(),
    });
    crate::result_options::patch(id, &json!({"clipboard":true}));
    Ok(json!({"enabled":true,"interval":interval()}))
}
#[tauri::command]
pub async fn result_watch_clipboard(window: WebviewWindow, enabled: bool) -> Result<Value, String> {
    let id = window.label().to_string();
    tauri::async_runtime::spawn_blocking(move || watch(&id, enabled))
        .await
        .map_err(|e| e.to_string())?
}
fn poll(id: &str, options: &Value) -> Result<Value, String> {
    let mut slot = WATCH.lock().map_err(|_| "剪贴板监听锁定")?;
    let Some(watch) = slot.as_mut().filter(|w| w.window == id) else {
        return Ok(json!({"enabled":false,"interval":interval()}));
    };
    let response = json!({"enabled":true,"interval":interval()});
    if crate::clipboard::busy() {
        return Ok(response);
    }
    let seq = crate::clipboard::sequence();
    if seq.is_some() && seq == watch.sequence {
        return Ok(response);
    }
    let content = crate::clipboard::read()?;
    let hash = content.fingerprint();
    // Compare the sequence again: a concurrent copy must be observed on the next poll.
    if seq != crate::clipboard::sequence() {
        return Ok(response);
    }
    let fresh = hash != watch.hash;
    watch.sequence = seq;
    watch.hash = hash.clone();
    if !fresh || crate::clipboard::own(&hash, seq) {
        return Ok(response);
    }
    match content {
        crate::clipboard::Content::Text(text) => {
            let patch = input_patch(id, options, false, &text)?;
            crate::result_windows::replace_input(id, patch)?;
        }
        crate::clipboard::Content::Image(frame) => {
            submit_image(id, Arc::new(frame), options, true, None)?
        }
        crate::clipboard::Content::Empty => {}
    }
    Ok(response)
}
#[tauri::command]
pub async fn result_poll_clipboard(window: WebviewWindow, options: Value) -> Result<Value, String> {
    let id = window.label().to_string();
    tauri::async_runtime::spawn_blocking(move || poll(&id, &options))
        .await
        .map_err(|e| e.to_string())?
}
pub fn closed(id: &str) {
    if let Ok(mut engines) = OCR_ENGINES.lock() {
        engines.remove(id);
    }
    if let Ok(mut images) = OCR_IMAGES.lock() {
        images.remove(id);
    }
    if let Ok(mut watch) = WATCH.lock() {
        if watch.as_ref().is_some_and(|w| w.window == id) {
            *watch = None;
        }
    }
    if let Ok(mut jobs) = JOBS.lock() {
        jobs.pending.remove(id);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pasted_png_is_decoded_as_rgba() {
        let f = crate::capture::Frame {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
            pixels: vec![255; 16],
        };
        let data = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(f.png().unwrap())
        );
        let decoded = decode(&data).unwrap();
        assert_eq!(
            (decoded.width, decoded.height, decoded.pixels.len()),
            (2, 2, 16)
        );
        assert!(decode("data:text/plain;base64,YWJj").is_err());
        assert!(decode("data:image/png;base64,YWJj").is_err());
    }
}
