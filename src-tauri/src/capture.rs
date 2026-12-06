use base64::Engine;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
#[derive(Clone)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}
impl Frame {
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
            writer
                .write_image_data(&self.pixels)
                .map_err(|e| e.to_string())?;
        }
        Ok(bytes)
    }
    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Result<Self, String> {
        if w < 2
            || h < 2
            || x.checked_add(w).is_none_or(|r| r > self.width)
            || y.checked_add(h).is_none_or(|b| b > self.height)
        {
            return Err("选区超出屏幕范围".into());
        }
        let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
        for row in y..y + h {
            let start = (row * self.width + x) as usize * 4;
            pixels.extend_from_slice(&self.pixels[start..start + w as usize * 4]);
        }
        Ok(Frame {
            x: self.x + x as i32,
            y: self.y + y as i32,
            width: w,
            height: h,
            pixels,
        })
    }
}
pub fn grab(rect: Option<(i32, i32, u32, u32)>) -> Result<Frame, String> {
    use enigo::Mouse;
    let monitors = xcap::Monitor::all().map_err(|e| format!("无法枚举显示器：{e}"))?;
    let point = if let Some((x, y, _, _)) = rect {
        (x, y)
    } else {
        enigo::Enigo::new(&enigo::Settings::default())
            .ok()
            .and_then(|e| e.location().ok())
            .unwrap_or((0, 0))
    };
    let monitor = monitors
        .iter()
        .find(|m| {
            m.x()
                .ok()
                .is_some_and(|x| point.0 >= x && point.0 < x + m.width().unwrap_or(0) as i32)
                && m.y()
                    .ok()
                    .is_some_and(|y| point.1 >= y && point.1 < y + m.height().unwrap_or(0) as i32)
        })
        .or_else(|| monitors.iter().find(|m| m.is_primary().unwrap_or(false)))
        .or_else(|| monitors.first())
        .ok_or("未找到显示器")?;
    let x = monitor.x().map_err(|e| e.to_string())?;
    let y = monitor.y().map_err(|e| e.to_string())?;
    if let Some((rx, ry, w, h)) = rect {
        let (local_x, local_y) = checked_region(
            rx,
            ry,
            w,
            h,
            x,
            y,
            monitor.width().map_err(|e| e.to_string())?,
            monitor.height().map_err(|e| e.to_string())?,
        )?;
        let image = monitor
            .capture_region(local_x, local_y, w, h)
            .map_err(|e| format!("截图失败，请检查系统屏幕录制权限：{e}"))?;
        return Ok(Frame {
            x: rx,
            y: ry,
            width: image.width(),
            height: image.height(),
            pixels: image.into_raw(),
        });
    }
    let image = monitor
        .capture_image()
        .map_err(|e| format!("截图失败，请检查系统屏幕录制权限：{e}"))?;
    let frame = Frame {
        x,
        y,
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    };
    Ok(frame)
}
fn checked_region(
    rx: i32,
    ry: i32,
    w: u32,
    h: u32,
    mx: i32,
    my: i32,
    mw: u32,
    mh: u32,
) -> Result<(u32, u32), String> {
    let x = rx
        .checked_sub(mx)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or("选区超出屏幕范围")?;
    let y = ry
        .checked_sub(my)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or("选区超出屏幕范围")?;
    if w < 2
        || h < 2
        || x.checked_add(w).is_none_or(|r| r > mw)
        || y.checked_add(h).is_none_or(|b| b > mh)
    {
        return Err("选区超出屏幕范围".into());
    }
    Ok((x, y))
}
#[cfg(test)]
mod region_capture_tests {
    use super::*;
    #[test]
    fn region_bounds_support_negative_monitor_coordinates_and_reject_overflow() {
        assert_eq!(
            checked_region(-1800, 100, 800, 240, -1920, 0, 1920, 1080).unwrap(),
            (120, 100)
        );
        assert!(checked_region(-2000, 0, 200, 200, -1920, 0, 1920, 1080).is_err());
        assert!(checked_region(100, 100, u32::MAX, 200, 0, 0, 1920, 1080).is_err());
        assert!(checked_region(i32::MAX, 0, 100, 100, i32::MIN, 0, 1920, 1080).is_err())
    }
}
struct Capture {
    frame: Frame,
    mode: String,
    frozen: bool,
    owner: Option<(u32, u32)>,
    restore_main_on_cancel: bool,
    exclude_windows: bool,
    dynamic_target: Option<String>,
    translate_once: bool,
}
static SELECT_REQUEST: Mutex<()> = Mutex::new(());
static CAPTURES: LazyLock<Mutex<HashMap<String, Capture>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
pub fn selecting() -> bool {
    CAPTURES.lock().ok().is_some_and(|c| !c.is_empty())
}
pub fn show(app: &tauri::AppHandle, mode: &str) -> Result<(), String> {
    let target = (mode == "dynamic")
        .then(crate::dynamic::selection_target)
        .flatten();
    show_for(app, mode, target, false)
}
pub fn show_dynamic_now(app: &tauri::AppHandle, target: Option<String>) -> Result<(), String> {
    show_for(app, "dynamic", target, true)
}
fn show_for(
    app: &tauri::AppHandle,
    mode: &str,
    dynamic_target: Option<String>,
    translate_once: bool,
) -> Result<(), String> {
    let Ok(_selection) = SELECT_REQUEST.try_lock() else {
        return Ok(());
    };
    if !CAPTURES.lock().map_err(|_| "截图库锁定")?.is_empty() {
        return Ok(());
    }
    let settings = crate::config::read()?;
    let owner = crate::system::foreground();
    let main_hidden = crate::capture_visibility::hide_main(app);
    let exclude = mode == "dynamic" || settings["hide_on_quick_actions"].as_bool().unwrap_or(true);
    std::thread::sleep(Duration::from_millis(100));
    let frame = match crate::capture_visibility::scene(app, None, exclude) {
        Ok(frame) => frame,
        Err(e) => {
            if main_hidden {
                crate::capture_visibility::restore_main(app);
            }
            return Err(e);
        }
    };
    let label = format!("capture-{}", crate::id());
    let (x, y, w, h) = (frame.x, frame.y, frame.width, frame.height);
    CAPTURES.lock().map_err(|_| "截图库锁定")?.insert(
        label.clone(),
        Capture {
            frame,
            mode: mode.to_owned(),
            owner,
            restore_main_on_cancel: main_hidden,
            exclude_windows: exclude,
            dynamic_target,
            translate_once,
            frozen: crate::config::read()?["freeze_screen_on_ocr"]
                .as_bool()
                .unwrap_or(false),
        },
    );
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let result =
            WebviewWindowBuilder::new(&handle, &label, WebviewUrl::App("capture.html".into()))
                .title(crate::localization::text("研译 · 选择截图区域"))
                .transparent(true)
                .shadow(false)
                .decorations(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .visible(false)
                .data_directory(crate::root().unwrap().join("webview-data"))
                .build();
        match result {
            Ok(win) => {
                let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
                let _ = win.set_size(tauri::PhysicalSize::new(w, h));
                let _ = win.show();
                let _ = win.set_focus();
            }
            Err(e) => {
                forget(&label);
                let _ = handle.emit("runtime-error", format!("无法打开截图选区：{e}"));
            }
        }
    })
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn get_capture(window: tauri::WebviewWindow) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
    let (width, height, frame, mode) = {
        let map = CAPTURES.lock().map_err(|_| "截图库锁定")?;
        let c = map.get(window.label()).ok_or("截图已结束")?;
        (c.frame.width, c.frame.height, c.frozen.then(|| c.frame.clone()), c.mode.clone())
    };
    let config = crate::config::read()?;
    let image = match frame.as_ref() {
        Some(frame) => format!("data:image/png;base64,{}",base64::engine::general_purpose::STANDARD.encode(frame.png()?)),
        None => String::new(),
    };
    Ok(
        json!({"width":width,"height":height,"image":image,"frozen":frame.is_some(),"dim":config["dim_screen_during_ocr"].as_bool().unwrap_or(false),"dim_strength":config["ocr_dim_strength"].as_u64().unwrap_or(60),"capture_line_style":config["capture_line_style"],"capture_line_color":config["capture_line_color"],"capture_line_width":config["capture_line_width"],"confirmation":config["capture_confirmation"],"mode":mode,"source":config[if mode=="dynamic"{"dynamic_source_language"}else{"ocr_translate_source_language"}],"target":config[if mode=="dynamic"{"dynamic_target_language"}else{"ocr_translate_target_language"}]}),
    )

    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn cancel_capture(window: tauri::WebviewWindow) -> Result<(), String> {
    forget(window.label());
    window.close().map_err(|e| e.to_string())
}
pub fn forget(label: &str) {
    let cancelled = CAPTURES
        .lock()
        .ok()
        .and_then(|mut map| map.remove(label))
        .is_some_and(|c| c.restore_main_on_cancel);
    if cancelled {
        if let Some(app) = crate::system::APP.get() {
            crate::capture_visibility::restore_main(app);
        }
    }
}
pub fn recognize(frame: &Frame, engine: &str, source: &str, target: &str) -> Result<Value, String> {
    recognize_for(frame, engine, source, target, None)
}
pub fn recognize_for(frame: &Frame, engine: &str, source: &str, target: &str, session: Option<&str>) -> Result<Value, String> {
    let native = match engine { "Windows" if cfg!(windows) => Some("windowsocr"), "Tesseract" if crate::native_ocr::tesseract_available() => Some("tesseract"), _ => None };
    let usage = native.map(|key|crate::model_lifecycle::begin_use(key,session)).transpose()?;
    let _activity = native.zip(usage.as_ref()).map(|(key,usage)|crate::model_lifecycle::Activity{key,ticket:usage.ticket(),phase:1});
    if let (Some(key),Some(usage))=(native,usage.as_ref()) {crate::model_lifecycle::loading(key,usage.ticket())?;}
    let temp = crate::root()?
        .join("data/temp")
        .join(format!("ocr-{}.png", crate::id()));
    std::fs::create_dir_all(temp.parent().unwrap()).map_err(|e| e.to_string())?;
    let png = frame.png()?;
    std::fs::write(&temp, &png).map_err(|e| e.to_string())?;
    let result = if native == Some("tesseract") {
        crate::native_ocr::recognize(frame,source)
    } else if engine == "Windows" {
        crate::system::windows_ocr(&temp, source)
    } else if engine.starts_with("preset:")
        || matches!(
            engine,
            "OpenAI API" | "Custom API" | "Gemini API" | "Claude API"
        )
    {
        let id = match engine {
            "OpenAI API" => "openai",
            "Custom API" => "openai-compatible",
            "Gemini API" => "gemini",
            "Claude API" => "anthropic",
            _ => engine,
        };
        let c = crate::config::read()?;
        let text = crate::providers::vision(
            id,
            &base64::engine::general_purpose::STANDARD.encode(&png),
            source,
            target,
            false,
            &c,
        )?;
        Ok(json!({"text":text,"items":[]}))
    } else if engine == crate::paddleocr_vl::ENGINE {
        crate::paddleocr_vl::run(json!({"action":"ocr","path":temp,"session":session}))
    } else {
        crate::inference::runtime(
            if engine == "EasyOCR" {
                "easyocr"
            } else {
                "ocr"
            },
            json!({"action":"ocr","path":temp,"engine":engine,"language":source,"executable":crate::model_tools::tesseract_path(),"session":session}),
        )
    };
    let _ = std::fs::remove_file(temp);
    if let (Some(key),Some(usage))=(native,usage.as_ref()) {
        if result.is_err() && crate::model_lifecycle::valid(key,usage.ticket()){crate::native_ocr::unload(key);}
        crate::model_lifecycle::finish(key,usage.ticket(),result.is_ok());
        if !crate::model_lifecycle::valid(key,usage.ticket()){return Err("已取消加载".into());}
    }
    result
}
#[tauri::command]
pub async fn submit_capture(
    window: tauri::WebviewWindow,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    source: String,
    target: String,
) -> Result<(), String> {
    let (crop, mode, frozen, owner, exclude, dynamic_target, translate_once) = {
        let m = CAPTURES.lock().map_err(|_| "截图库锁定")?;
        let c = m.get(window.label()).ok_or("截图已结束")?;
        (
            c.frame.crop(x, y, width, height)?,
            c.mode.clone(),
            c.frozen,
            c.owner,
            c.exclude_windows,
            c.dynamic_target.clone(),
            c.translate_once,
        )
    };
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        window.hide().map_err(|e| e.to_string())?;
        let captured = if !initial_frame_needed(&mode, &crate::config::read()?) {
            Ok(Frame {
                pixels: Vec::new(),
                ..crop
            })
        } else if frozen {
            Ok(crop)
        } else {
            std::thread::sleep(Duration::from_millis(35));
            crate::capture_visibility::scene(
                &app,
                Some((crop.x, crop.y, crop.width, crop.height)),
                exclude,
            )
        };
        let still_active = {
            let mut captures = CAPTURES.lock().map_err(|_| "截图锁定")?;
            if let Some(c) = captures.get_mut(window.label()) {
                c.restore_main_on_cancel = false;
                true
            } else {
                false
            }
        };
        let _ = window.close();
        forget(window.label());
        if !still_active {
            return Ok(());
        }
        let crop = match captured {
            Ok(v) => v,
            Err(e) => {
                show_error("ocr", &source, &target, e.clone());
                return Err(e);
            }
        };
        if mode == "dynamic" {
            crate::dynamic::start_at(
                &app,
                crop,
                &source,
                &target,
                owner,
                dynamic_target.as_deref(),
            )?;
            if translate_once {
                crate::dynamic::capture_now(&app)?;
            }
            return Ok(());
        }
        process_frame(
            crop,
            &source,
            &target,
            mode == "copy" || mode == "ocr_only",
            mode == "copy",
        )?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
pub fn process_frame(
    frame: Frame,
    source: &str,
    target: &str,
    ocr_only: bool,
    auto_copy: bool,
) -> Result<String, String> {
    let c = crate::config::read()?;
    let mode = if ocr_only { "ocr_only" } else { "ocr" };
    let image_token = ocr_only.then(crate::id);
    let frame = Arc::new(frame);
    let (job, ticket) = crate::result_windows::enqueue_at(
        json!({"source":"","translated":"","source_code":source,"target_code":target,"engine":if ocr_only { &c["ocr_engine"] } else { &c["translator_engine"] },"mode":mode,"ocr_image_token":image_token,"ocr_pending":true,"pending":false,"auto_copy":!ocr_only&&c["copy_translated_text"]==true}),
    )?;
    let engine = if ocr_only {
        c["ocr_engine"].as_str().unwrap_or("RapidOCR").to_owned()
    } else {
        crate::result_inputs::ocr_engine_for(&job, &c)
    };
    let effective = crate::result_windows::payload(&job)?;
    let source = effective["source_code"].as_str().unwrap_or(source);
    let target = effective["target_code"].as_str().unwrap_or(target);
    if let Some(token) = image_token.as_deref() {
        crate::result_inputs::retain_ocr_image(&job, token, frame.clone());
    }
    if !crate::result_windows::wait_for_presentation(&job, ticket) {
        return Ok(job);
    }
    let result = (|| {
        if ocr_only {
            let data = recognize_for(&frame, &engine, source, target, Some(&job))?;
            let text = data["text"].as_str().unwrap_or("");
            if text.trim().is_empty() {
                return Err("选区中没有识别到文字".into());
            }
            let accepted = crate::result_windows::update_at(
                &job,
                Some(ticket),
                json!({"source":text,"translated":"","ocr_pending":false,"pending":false}),
            )?;
            if auto_copy && accepted {
                crate::system::copy_text(text)?;
            }
            return Ok(());
        }
        let api = match engine.as_str() {
            "OpenAI API" => Some("openai"),
            "Custom API" => Some("openai-compatible"),
            "Gemini API" => Some("gemini"),
            "Claude API" => Some("anthropic"),
            _ => engine.starts_with("preset:").then_some(engine.as_str()),
        };
        if let Some(id) = api.filter(|id| crate::api_presets::profile(id, &c)["direct"] == true) {
            let library = crate::result_options::current(&job)["library"]
                .as_str()
                .map(str::to_owned);
            let data = crate::providers::direct_vision_with_context(
                id,
                &base64::engine::general_purpose::STANDARD.encode(frame.png()?),
                source,
                target,
                &c,
                library.as_deref(),
                Some(&job),
            )?;
            crate::result_windows::update_at(
                &job,
                Some(ticket),
                json!({"source":data["source"],"translated":data["translated"],"ocr_pending":false,"pending":false}),
            )?;
        } else {
            let data = recognize_for(&frame, &engine, source, target, Some(&job))?;
            let text = data["text"].as_str().unwrap_or("");
            if text.trim().is_empty() {
                return Err("选区中没有识别到文字".into());
            }
            crate::result_windows::update_at(
                &job,
                Some(ticket),
                json!({"source":text,"translated":"","ocr_pending":false,"pending":true}),
            )?;
        }
        Ok::<(), String>(())
    })();
    if let Err(error) = result {
        let _ = crate::result_windows::update_at(
            &job,
            Some(ticket),
            json!({"ocr_pending":false,"pending":false,"error":error}),
        );
    }
    Ok(job)
}
fn show_error(mode: &str, source: &str, target: &str, error: String) {
    let c = crate::config::read().unwrap_or_default();
    let _ = crate::result_windows::publish(
        json!({"source":"","translated":"","source_code":source,"target_code":target,"engine":c["translator_engine"].as_str().unwrap_or("hymt"),"mode":mode,"error":error,"auto_copy":false}),
    );
}
static SELECTION_BUSY: Mutex<()> = Mutex::new(());
pub fn selection(replace: bool) -> Result<(), String> {
    let _clipboard_activity = crate::clipboard::internal_activity();
    let _guard = SELECTION_BUSY.try_lock().map_err(|_| "选词任务正在进行")?;
    let c = crate::config::read()?;
    let source = c["selection_translate_source_language"]
        .as_str()
        .unwrap_or("en");
    let target = c["selection_translate_target_language"]
        .as_str()
        .unwrap_or("zh");
    let result: Result<(), String> = (|| {
        selection_phase("wait-shortcut-release");
        crate::system::wait_for_modifiers_released()?;
        selection_phase("focused-window");
        let hwnd = crate::system::foreground();
        if replace && hwnd.is_none() {
            return Err("当前系统无法确认目标窗口，已取消自动替换；请使用划词翻译后复制".into());
        }
        selection_phase("clipboard-snapshot");
        let snapshot = crate::system::snapshot_clipboard()?;
        selection_phase("clipboard-capture");
        crate::system::set_clipboard("")?;
        let cleared = crate::system::clipboard_sequence();
        selection_phase("send-copy");
        if let Err(error) = crate::system::chord(0x43) {
            let _ = snapshot.restore(cleared);
            return Err(error);
        }
        selection_phase("read-copy");
        let (captured, text) = crate::system::copied_selection(cleared)
            .unwrap_or_else(|| (crate::system::clipboard_sequence(), String::new()));
        if text.trim().is_empty() {
            selection_phase("restore-clipboard");
            snapshot.restore(captured)?;
            selection_phase("publish-result");
            return Err("没有获取到选中文字，请先选择文本；管理员窗口需以同等权限运行".into());
        }
        if hwnd.is_some() && crate::system::foreground() != hwnd {
            let _ = snapshot.restore(captured);
            return Err("取词期间目标窗口已改变，请重新选择文字后再试".into());
        }
        if !replace {
            selection_phase("restore-clipboard");
            snapshot.restore(captured)?;
            selection_phase("publish-result");
            // Preserve the external editor's focus until Ctrl+C has completed.
            if let Some(app) = crate::system::APP.get() {
                crate::capture_visibility::hide_main(app);
            }
            crate::result_windows::publish(
                json!({"source":text,"translated":"","source_code":source,"target_code":target,"engine":c["translator_engine"],"mode":"selection","pending":true,"auto_copy":c["copy_translated_text"].as_bool().unwrap_or(false)}),
            )?;
            return Ok(());
        }
        let translated = match crate::inference::translate(&text, source, target, None, false) {
            Ok(v) => v,
            Err(e) => {
                let _ = snapshot.restore(captured);
                return Err(e);
            }
        };
        let fallback = |error: String, expected: u32| -> Result<(), String> {
            let _ = snapshot.restore(expected);
            crate::result_windows::publish(
                json!({"source":text,"translated":translated,"source_code":source,"target_code":target,"engine":c["translator_engine"],"mode":"selection","error":format!("{error}，未替换选区；可手动复制译文。"),"auto_copy":false}),
            )
        };
        let unchanged = |sequence: u32| -> Result<(), String> {
            if crate::system::foreground() != hwnd {
                return Err("目标窗口已改变".into());
            }
            if crate::system::clipboard_sequence() != sequence {
                return Err("剪贴板已改变".into());
            }
            Ok(())
        };
        if let Err(error) = unchanged(captured) {
            return fallback(error, captured);
        }
        crate::system::set_clipboard("")?;
        let cleared_again = crate::system::clipboard_sequence();
        selection_phase("verify-selection");
        if let Err(error) = crate::system::checked_chord(0x43, || unchanged(cleared_again)) {
            return fallback(error, cleared_again);
        }
        let Some((verified, selected_now)) = crate::system::copied_selection(cleared_again) else {
            return fallback("未能重新确认选区".into(), cleared_again);
        };
        if let Err(error) = unchanged(verified) {
            return fallback(error, verified);
        }
        if selected_now.trim() != text.trim() {
            return fallback("选区已改变".into(), verified);
        }
        if let Err(error) = crate::system::set_clipboard(&translated) {
            return fallback(error, verified);
        }
        let copied = crate::system::clipboard_sequence();
        std::thread::sleep(Duration::from_millis(40));
        selection_phase("paste-translation");
        if let Err(error) = crate::system::checked_chord(0x56, || unchanged(copied)) {
            return fallback(error, copied);
        }
        std::thread::sleep(Duration::from_millis(160));
        if c["copy_translated_text"].as_bool().unwrap_or(false) {
            let _ = crate::config::record("copy", json!({"text":translated}));
        } else {
            snapshot.restore(copied)?
        }
        Ok(())
    })();
    if let Err(ref e) = result {
        show_error("selection", source, target, e.clone())
    }
    result
}
pub fn dispatch(app: &tauri::AppHandle, action: &str) -> Result<(), String> {
    match action {
        "toggle" => {
            if let Some(w) = app.get_webview_window("main") {
                if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) {
                    w.hide().map_err(|e| e.to_string())?
                } else {
                    w.show().map_err(|e| e.to_string())?;
                    w.unminimize().map_err(|e| e.to_string())?;
                    w.set_focus().map_err(|e| e.to_string())?
                }
            }
            Ok(())
        }
        "selection" => selection(false),
        "replace" => selection(true),
        "screenshot" | "copy" | "ocr" => show(
            app,
            if action == "screenshot" {
                "translate"
            } else if action == "ocr" {
                "ocr_only"
            } else {
                "copy"
            },
        ),
        "dynamic_select" | "dynamic" => show(app, "dynamic"),
        "dynamic_capture" => crate::dynamic::capture_now(app),
        "fullscreen" => {
            let main_hidden = crate::capture_visibility::hide_main(app);
            let c = crate::config::read()?;
            let frame = crate::capture_visibility::scene(
                app,
                None,
                c["hide_on_quick_actions"].as_bool().unwrap_or(true),
            );
            if frame.is_err() && main_hidden {
                crate::capture_visibility::restore_main(app);
            }
            process_frame(
                frame?,
                c["ocr_translate_source_language"].as_str().unwrap_or("en"),
                c["ocr_translate_target_language"].as_str().unwrap_or("zh"),
                false,
                false,
            )
            .map(|_| ())
        }
        _ => Err("操作无效".into()),
    }
}
pub fn shutdown(app: &tauri::AppHandle) {
    crate::dynamic::stop(app);
    let labels = CAPTURES
        .lock()
        .map(|map| map.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    for label in labels {
        if let Some(w) = app.get_webview_window(&label) {
            let _ = w.close();
        }
    }
}
fn selection_phase(value: &str) {
    if let Ok(root) = crate::root() {
        let _ = crate::config::atomic(
            &root.join("data/selection-status.json"),
            &json!({"phase":value,"time":chrono::Local::now().to_rfc3339(),"foreground":crate::system::foreground()}),
        );
    }
}

pub fn initial_frame_needed(mode: &str, config: &Value) -> bool {
    mode != "dynamic" || config["dynamic_initial_translate"] == true
}
#[cfg(test)]
mod initial_capture_tests {
    #[test]
    fn dynamic_selection_does_not_capture_until_requested_by_default() {
        let defaults = crate::config::defaults();
        assert!(!super::initial_frame_needed("dynamic", &defaults));
        assert!(super::initial_frame_needed(
            "dynamic",
            &serde_json::json!({"dynamic_initial_translate":true})
        ));
        for mode in ["ocr", "copy", "ocr_only"] {
            assert!(super::initial_frame_needed(mode, &defaults));
        }
    }
}
