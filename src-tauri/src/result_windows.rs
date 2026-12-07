use std::{
    collections::{HashMap, HashSet},
    fs,
    sync::{Condvar, LazyLock, Mutex},
    time::{Duration, Instant},
};
use tauri::{WebviewUrl, WebviewWindow, WebviewWindowBuilder};
static RESULTS: LazyLock<Mutex<HashMap<String, serde_json::Value>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static PENDING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
static PUBLISH: Mutex<()> = Mutex::new(());
static SELECTION_SLOT: Mutex<Option<String>> = Mutex::new(None);
static OCR_TEXT_SLOT: Mutex<Option<String>> = Mutex::new(None);
static OCR_SLOT: Mutex<Option<String>> = Mutex::new(None);
static TRANSLATION_SLOT: Mutex<Option<String>> = Mutex::new(None);
static READY: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
static PRESENTED: LazyLock<(Mutex<HashMap<String, u64>>, Condvar)> =
    LazyLock::new(|| (Mutex::new(HashMap::new()), Condvar::new()));
static GEOMETRY_TOUCHED: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
fn valid_id(id: &str) -> bool {
    id.len() == 39 && id.starts_with("result-") && id[7..].bytes().all(|c| c.is_ascii_hexdigit())
}
fn queue_path(id: &str) -> Result<std::path::PathBuf, String> {
    if !valid_id(id) {
        return Err("结果标识无效".into());
    }
    Ok(super::root()?
        .join("data")
        .join("ui-results")
        .join(format!("{id}.json")))
}
fn valid_payload(id: &str, v: &serde_json::Value) -> bool {
    v["id"].as_str() == Some(id)
        && ["source", "translated"]
            .iter()
            .all(|k| v[*k].as_str().map(|s| s.len() <= 2000000).unwrap_or(false))
        && ["source_code", "target_code"].iter().all(|k| {
            v[*k]
                .as_str()
                .map(|s| s.len() <= 8 && s.bytes().all(|c| c.is_ascii_lowercase()))
                .unwrap_or(false)
        })
        && matches!(
            v["mode"].as_str(),
            Some("ocr" | "ocr_only" | "dynamic" | "selection" | "text")
        )
}
// An idle translator opened from Settings is a reusable target for either task.
// Once used, its concrete task type still respects the independent reuse switches.
fn reusable_mode(incoming: &str, existing: &str, shared: bool) -> bool {
    if incoming == "ocr_only" {
        return existing == "ocr_only";
    }
    if shared {
        return ["text", "ocr", "selection"].contains(&existing);
    }
    match incoming {
        "ocr" => ["text", "ocr"].contains(&existing),
        "text" | "selection" => ["text", "selection"].contains(&existing),
        _ => false,
    }
}
#[cfg(test)]
#[test]
fn settings_opened_translator_is_a_reuse_candidate_without_crossing_popup_types() {
    for shared in [false, true] {
        assert!(reusable_mode("ocr", "text", shared));
        assert!(reusable_mode("selection", "text", shared));
        assert!(!reusable_mode("ocr", "dynamic", shared));
        assert!(!reusable_mode("selection", "ocr_only", shared));
        assert!(!reusable_mode("ocr_only", "text", shared));
    }
    assert!(reusable_mode("ocr_only", "ocr_only", false));
    assert!(!reusable_mode("selection", "ocr", false));
    assert!(reusable_mode("selection", "ocr", true));
}
pub fn enqueue(payload: serde_json::Value) -> Result<String, String> {
    enqueue_at(payload).map(|(id, _)| id)
}
pub fn enqueue_at(mut payload: serde_json::Value) -> Result<(String, u64), String> {
    use tauri::{Emitter, Manager};
    let _publish = PUBLISH.lock().map_err(|_| "结果锁定")?;
    let is_ocr = payload["mode"] == "ocr" || payload["mode"] == "ocr_only";
    let config = crate::config::read()?;
    let shared = config["share_translation_window"].as_bool().unwrap_or(true)
        && ["text", "ocr", "selection"].contains(&payload["mode"].as_str().unwrap_or(""));
    let slot = if shared {
        &TRANSLATION_SLOT
    } else if payload["mode"] == "ocr_only" {
        &OCR_TEXT_SLOT
    } else if is_ocr {
        &OCR_SLOT
    } else {
        &SELECTION_SLOT
    };
    let reuse = shared
        || ((is_ocr || payload["mode"] == "selection" || payload["mode"] == "text")
            && config[if is_ocr {
                "reuse_ocr_window"
            } else {
                "reuse_selection_window"
            }]
            .as_bool()
            .unwrap_or(true));
    let existing = if reuse {
        slot.lock()
            .ok()
            .and_then(|s| s.clone())
            .filter(|id| {
                self::payload(id).is_ok_and(|v| {
                    reusable_mode(
                        payload["mode"].as_str().unwrap_or(""),
                        v["mode"].as_str().unwrap_or(""),
                        shared,
                    )
                })
            })
            .or_else(|| {
                RESULTS.lock().ok().and_then(|map| {
                    map.iter()
                        .filter(|(_, v)| {
                            reusable_mode(
                                payload["mode"].as_str().unwrap_or(""),
                                v["mode"].as_str().unwrap_or(""),
                                shared,
                            )
                        })
                        .map(|(id, _)| id.clone())
                        .max()
                })
            })
    } else {
        None
    };
    let id = existing
        .clone()
        .unwrap_or_else(|| format!("result-{}", crate::id()));
    payload["id"] = serde_json::json!(id);
    let revision = if existing.is_some() {
        RESULTS
            .lock()
            .ok()
            .and_then(|m| {
                m.get(&id)
                    .map(|v| v["job_revision"].as_u64().unwrap_or(0) + 1)
            })
            .unwrap_or(0)
    } else {
        0
    };
    payload["job_revision"] = serde_json::json!(revision);
    if !valid_payload(&id, &payload) {
        return Err("翻译结果无效".into());
    }
    crate::model_lifecycle::session_opened(&id);
    let options = if existing.is_some() {
        crate::result_options::current(&id)
    } else {
        let options =
            crate::result_options::opening(&config, payload["mode"].as_str().unwrap_or("text"));
        crate::result_options::register(&id, payload["mode"].as_str().unwrap_or("text"), &options);
        options
    };
    crate::result_options::apply_direction(&mut payload, &options);
    payload["window_options"] = options;
    RESULTS
        .lock()
        .map_err(|_| "结果锁定")?
        .insert(id.clone(), payload.clone());
    if let Err(e) = crate::config::atomic(&queue_path(&id)?, &payload) {
        forget(&id);
        return Err(e);
    }
    if is_ocr || payload["mode"] == "selection" || payload["mode"] == "text" {
        if let Ok(mut slot) = slot.lock() {
            if slot.as_ref().is_none_or(|id| {
                !self::payload(id).is_ok_and(|v| {
                    reusable_mode(
                        payload["mode"].as_str().unwrap_or(""),
                        v["mode"].as_str().unwrap_or(""),
                        shared,
                    )
                })
            }) {
                *slot = Some(id.clone());
            }
        }
    }
    if existing.is_some() {
        if let Some(app) = crate::system::APP.get() {
            if let Some(w) = app.get_webview_window(&id) {
                let _ = w.set_title(&crate::localization::text(if payload["mode"] == "ocr" {
                    "研译 · 截图翻译"
                } else if payload["mode"] == "ocr_only" {
                    "研译 · 截图识字"
                } else {
                    "研译 · 划词翻译"
                }));
                let _ = app.emit_to(&id, "result-replace", payload);
                let _ = fs::remove_file(queue_path(&id)?);
                if READY.lock().ok().is_some_and(|ready|ready.contains(&id)) {
                    let _ = w.show();
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }
        }
    }
    if let Some(app) = crate::system::APP.get() {
        schedule_open(app, &id);
    }
    Ok((id, revision))
}
/// Give the empty result window its first paint before starting expensive OCR.
/// The timeout keeps a missing webview acknowledgement from stalling the job.
pub fn wait_for_presentation(id: &str, revision: u64) -> bool {
    if crate::system::APP.get().is_none() {
        return true;
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    let (lock, signal) = &*PRESENTED;
    let Ok(mut presented) = lock.lock() else {
        return false;
    };
    loop {
        if !payload(id)
            .ok()
            .is_some_and(|v| v["job_revision"].as_u64() == Some(revision))
        {
            return false;
        }
        if presented.get(id) == Some(&revision) || Instant::now() >= deadline {
            return true;
        }
        let Ok(next) = signal.wait_timeout(
            presented,
            deadline.saturating_duration_since(Instant::now()),
        ) else {
            return false;
        };
        presented = next.0;
    }
}
#[tauri::command]
pub async fn result_ready(window: WebviewWindow, revision: Option<u64>) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (send, receive)=std::sync::mpsc::sync_channel(1);
        let handle=window.clone();
        window.run_on_main_thread(move || {
            let result=(|| {
                let value=payload(handle.label())?;
                if revision.is_some_and(|revision|value["job_revision"].as_u64().unwrap_or(0)!=revision) {return Ok(false);}
                crate::window_visibility::ensure_visible(&handle)?;
                handle.show().map_err(|e|e.to_string())?;
                handle.set_focus().map_err(|e|e.to_string())?;
                Ok(true)
            })();
            let _=send.send(result);
        }).map_err(|e|e.to_string())?;
        receive.recv_timeout(Duration::from_secs(5)).map_err(|_|"小窗显示超时".to_owned())?
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub fn result_presented(window: WebviewWindow, revision: u64) -> Result<(), String> {
    let value = payload(window.label())?;
    if value["job_revision"].as_u64().unwrap_or(0) == revision {
        READY.lock().map_err(|_|"窗口状态锁定")?.insert(window.label().into());
        PRESENTED
            .0
            .lock()
            .map_err(|_| "窗口状态锁定")?
            .insert(window.label().into(), revision);
        PRESENTED.1.notify_all();
    }
    Ok(())
}
pub fn presented_revision(id: &str) -> Option<u64> {
    PRESENTED.0.lock().ok()?.get(id).copied()
}
pub fn publish(payload: serde_json::Value) -> Result<(), String> {
    enqueue(payload).map(|_| ())
}
pub fn active(id: &str) -> bool {
    RESULTS.lock().ok().is_some_and(|v| v.contains_key(id))
}
pub fn payload(id: &str) -> Result<serde_json::Value, String> {
    RESULTS
        .lock()
        .map_err(|_| "结果锁定")?
        .get(id)
        .cloned()
        .ok_or("结果不存在".into())
}
/// Replace content without recreating, positioning or focusing the window.
pub fn replace_input(
    id: &str,
    patch: serde_json::Value,
) -> Result<(u64, serde_json::Value), String> {
    replace_input_for_image(id, patch, None)
}
pub fn replace_input_for_image(
    id: &str,
    patch: serde_json::Value,
    expected_image: Option<&str>,
) -> Result<(u64, serde_json::Value), String> {
    use tauri::Emitter;
    let _publish = PUBLISH.lock().map_err(|_| "结果锁定")?;
    let value = {
        let mut map = RESULTS.lock().map_err(|_| "结果锁定")?;
        let old = map.get(id).ok_or("翻译小窗已关闭")?;
        if expected_image.is_some_and(|token| old["ocr_image_token"] != token) {
            return Err("截图已更新，本次重新识别已取消".into());
        }
        let mut value = old.clone();
        value
            .as_object_mut()
            .ok_or("结果无效")?
            .remove("client_revision");
        for (k, v) in patch.as_object().ok_or("输入无效")? {
            value[k] = v.clone();
        }
        value["job_revision"] = serde_json::json!(old["job_revision"].as_u64().unwrap_or(0) + 1);
        if !valid_payload(id, &value) {
            return Err("输入内容或语言无效".into());
        }
        map.insert(id.into(), value.clone());
        value
    };
    if let Some(app) = crate::system::APP.get() {
        let _ = app.emit_to(id, "result-replace", value.clone());
    }
    Ok((value["job_revision"].as_u64().unwrap(), value))
}
pub fn update_at(id: &str, ticket: Option<u64>, patch: serde_json::Value) -> Result<bool, String> {
    use tauri::Emitter;
    let payload = {
        let mut map = RESULTS.lock().map_err(|_| "结果锁定")?;
        let Some(v) = map.get_mut(id) else {
            return Ok(false);
        };
        if ticket.is_some_and(|revision| v["job_revision"].as_u64() != Some(revision)) {
            return Ok(false);
        }
        if let Some(p) = patch.as_object() {
            for (k, value) in p {
                v[k] = value.clone();
            }
        }
        v["job_revision"] = serde_json::json!(v["job_revision"].as_u64().unwrap_or(0) + 1);
        v.clone()
    };
    if let Some(app) = crate::system::APP.get() {
        let _ = app.emit_to(id, "result-update", payload);
    }
    Ok(true)
}
#[tauri::command]
pub async fn open_popup_type(app: tauri::AppHandle, kind: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if kind == "dynamic" {
            return crate::dynamic::open_idle(&app);
        }
        let c = crate::config::read()?;
        let value = empty_popup(&kind, &c)?;
        let reuse = c[if kind == "ocr_only" {
            "reuse_ocr_window"
        } else {
            "reuse_selection_window"
        }] != false
            || (kind == "translation" && c["share_translation_window"] != false);
        let shared = kind == "translation" && c["share_translation_window"] != false;
        let incoming = if kind == "ocr_only" {
            "ocr_only"
        } else {
            "text"
        };
        let existing = RESULTS
            .lock()
            .map_err(|_| "结果锁定")?
            .iter()
            .filter(|(_, v)| {
                if !reuse {
                    false
                } else {
                    reusable_mode(incoming, v["mode"].as_str().unwrap_or(""), shared)
                }
            })
            .map(|(id, _)| id.clone())
            .max();
        if let Some(w) = existing.and_then(|id| {
            use tauri::Manager;
            app.get_webview_window(&id)
        }) {
            if READY.lock().ok().is_some_and(|ready|ready.contains(w.label())) {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            return Ok(());
        }
        enqueue(value).map(|_| ())
    })
    .await
    .map_err(|e| e.to_string())?
}
fn empty_popup(kind: &str, c: &serde_json::Value) -> Result<serde_json::Value, String> {
    let ocr = match kind {
        "translation" => false,
        "ocr_only" => true,
        _ => return Err("小窗类型无效".into()),
    };
    Ok(
        serde_json::json!({"mode":if ocr{"ocr_only"}else{"text"},"source":"","translated":"","source_code":c["ocr_translate_source_language"].as_str().unwrap_or("en"),"target_code":c["ocr_translate_target_language"].as_str().unwrap_or("zh"),"engine":c[if ocr{"ocr_engine"}else{"translator_engine"}],"pending":false,"ocr_pending":false,"auto_copy":false}),
    )
}
#[tauri::command]
pub async fn open_translator(
    text: String,
    translated: String,
    source: String,
    target: String,
) -> Result<(), String> {
    // WebView2 cannot create another webview inside its synchronous IPC callback.
    // Keep the entire enqueue/build scheduling path outside the UI callback.
    tauri::async_runtime::spawn_blocking(move || {
        let config = crate::config::read()?;
        enqueue(serde_json::json!({"source":text,"translated":translated,"source_code":source,"target_code":target,"engine":config["translator_engine"],"mode":"text","auto_copy":false})).map(|_| ())
    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn get_result(window: WebviewWindow) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let id = window.label();
        let value = RESULTS
            .lock()
            .map_err(|_| "结果正在使用中")?
            .get(id)
            .cloned()
            .ok_or("找不到翻译结果")?;
        let _ = fs::remove_file(queue_path(id)?);
        Ok(value)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn result_pin(window: WebviewWindow, pinned: bool) -> Result<(), String> {
    if !valid_id(window.label()) {
        return Err("无效窗口".into());
    }
    window
        .set_always_on_top(pinned)
        .map_err(|e| e.to_string())?;
    crate::result_options::patch(window.label(), &serde_json::json!({"pinned":pinned}));
    Ok(())
}
#[tauri::command]
pub fn result_close(window: WebviewWindow) -> Result<(), String> {
    if !valid_id(window.label()) {
        return Err("无效窗口".into());
    }
    // Programmatic close can reach destruction before CloseRequested is handled.
    // Keep the payload/type alive until geometry has been saved.
    save_webview_geometry(&window);
    window.close().map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn result_window_action(window: WebviewWindow, action: String) -> Result<bool, String> {
    if !valid_id(window.label()) {
        return Err("无效窗口".into());
    }
    if let Some(edge) = action.strip_prefix("resize:") {
        let direction = match edge {
            "n" => "North",
            "s" => "South",
            "w" => "West",
            "e" => "East",
            "nw" => "NorthWest",
            "ne" => "NorthEast",
            "sw" => "SouthWest",
            "se" => "SouthEast",
            _ => return Err("无效边框".into()),
        };
        if !window.is_maximized().map_err(|e| e.to_string())? {
            let webview: &tauri::Webview = window.as_ref();
            webview
                .window()
                .start_resize_dragging(
                    serde_json::from_value(serde_json::json!(direction))
                        .map_err(|_| "无法识别调整方向")?,
                )
                .map_err(|e| e.to_string())?;
        }
        return Ok(false);
    }
    match action.as_str() {
        "minimize" => {
            window.minimize().map_err(|e| e.to_string())?;
            Ok(false)
        }
        "maximize" => {
            let maximized = window.is_maximized().map_err(|e| e.to_string())?;
            if maximized {
                window.unmaximize()
            } else {
                window.maximize()
            }
            .map_err(|e| e.to_string())?;
            Ok(!maximized)
        }
        "drag" => {
            window.start_dragging().map_err(|e| e.to_string())?;
            Ok(false)
        }
        _ => Err("无效窗口操作".into()),
    }
}
#[tauri::command]
pub fn result_fit(window: WebviewWindow, height: f64) -> Result<(), String> {
    if GEOMETRY_TOUCHED
        .lock()
        .map_err(|_| "窗口状态锁定")?
        .contains(window.label())
        || window.is_maximized().unwrap_or(false)
    {
        return Ok(());
    }
    if crate::config::read()?["remember_result_geometry"]
        .as_bool()
        .unwrap_or(false)
        && mode(&window)
            .and_then(|m| geometry_path(&m).ok())
            .is_some_and(|p| p.exists())
    {
        return Ok(());
    }
    if !valid_id(window.label()) || !height.is_finite() {
        return Err("无效窗口尺寸".into());
    }
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let width = window.inner_size().map_err(|e| e.to_string())?.width as f64 / scale;
    let available = window
        .current_monitor()
        .ok()
        .flatten()
        .map(|m| m.work_area().size.height as f64 / m.scale_factor())
        .unwrap_or(520.0)
        .max(220.0);
    window
        .set_size(tauri::LogicalSize::new(
            width,
            height.clamp(340.0_f64.min(available), 520.0_f64.min(available)),
        ))
        .map_err(|e| e.to_string())?;
    crate::window_visibility::ensure_visible(&window)
}
pub fn geometry_changed(window: &tauri::Window) {
    if valid_id(window.label())
        && READY
            .lock()
            .ok()
            .is_some_and(|s| s.contains(window.label()))
    {
        if let Ok(mut s) = GEOMETRY_TOUCHED.lock() {
            s.insert(window.label().into());
        }
    }
}
pub fn forget(label: &str) {
    crate::model_lifecycle::session_closed(label);
    crate::result_options::closed(label);
    crate::result_inputs::closed(label);
    if let Ok(mut values) = RESULTS.lock() {
        values.remove(label);
    }
    if let Ok(mut p) = PENDING.lock() {
        p.remove(label);
    }
    for slot in [
        &SELECTION_SLOT,
        &OCR_SLOT,
        &OCR_TEXT_SLOT,
        &TRANSLATION_SLOT,
    ] {
        if let Ok(mut slot) = slot.lock() {
            if slot.as_deref() == Some(label) {
                *slot = None;
            }
        }
    }
    if let Ok(mut s) = READY.lock() {
        s.remove(label);
    }
    if let Ok(mut presented) = PRESENTED.0.lock() {
        presented.remove(label);
    }
    PRESENTED.1.notify_all();
    if let Ok(mut s) = GEOMETRY_TOUCHED.lock() {
        s.remove(label);
    }
}
pub fn dismiss(label: &str) {
    crate::translation_context::clear(label);
    if let Ok(path) = queue_path(label) {
        let _ = fs::remove_file(path);
    }
    forget(label);
}
/// Schedule creation immediately; the disk watcher only recovers queued files.
fn schedule_open(app: &tauri::AppHandle, id: &str) {
    use tauri::Manager;
    if app.get_webview_window(id).is_some() {
        return;
    }
    {
        let Ok(mut pending) = PENDING.lock() else {
            return;
        };
        if !pending.insert(id.to_owned()) {
            return;
        }
    }
    let handle = app.clone();
    let label = id.to_owned();
    if app
        .run_on_main_thread(move || {
            let Ok(value) = payload(&label) else { return };
            let Ok(root) = super::root() else {
                forget(&label);
                return;
            };
            let title = match value["mode"].as_str() {
                Some("ocr") => "研译 · 截图翻译",
                Some("ocr_only") => "研译 · 截图识字",
                Some("dynamic") => "研译 · 实时翻译",
                Some("text") => "研译 · 文本翻译",
                _ => "研译 · 划词翻译",
            };
            let minimum = minimum_size(crate::result_options::current(&label)["immersive"] == true);
            let result =
                WebviewWindowBuilder::new(&handle, &label, WebviewUrl::App("result.html".into()))
                    .title(crate::localization::text(title))
                    .inner_size(640.0, 360.0)
                    .min_inner_size(minimum.0, minimum.1)
                    .decorations(false)
                    .transparent(true)
                    .shadow(crate::config::read().ok().is_none_or(|c| {
                        c["result_styles"][geometry_name(value["mode"].as_str().unwrap_or("text"))]
                            ["window_shadow"]
                            != false
                    }))
                    .theme(Some(tauri::Theme::Light))
                    .always_on_top(crate::result_options::current(&label)["pinned"] != false)
                    .visible(false)
                    .data_directory(root.join("webview-data"))
                    .center()
                    .build();
            match result {
                Ok(w) => {
                    let _ = crate::popup_frame::prepare(&w);
                    crate::model_lifecycle::session_opened(&label);
                    #[cfg(windows)]
                    crate::edit_menu::install(&w);
                    let restored = crate::config::read()
                        .ok()
                        .is_some_and(|c| c["remember_result_geometry"] == true)
                        && restore_geometry(&w).unwrap_or(false);
                    // A remembered position wins over live translation's placement
                    // beside the capture region. All popup types use this path.
                    if !restored {
                        crate::dynamic::position_result(&w);
                    }
                    let _ = crate::window_visibility::ensure_visible(&w);
                    // The page reveals the window only after its actual preset,
                    // fonts, toolbar constraints and initial fit have settled.
                }
                Err(_) => {
                    let _ = fs::remove_file(queue_path(&label).unwrap_or_default());
                    forget(&label);
                }
            }
        })
        .is_err()
    {
        forget(id);
    }
}
pub fn start(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        let folder = match super::root() {
            Ok(p) => p.join("data/ui-results"),
            Err(_) => return,
        };
        if let Ok(files) = fs::read_dir(folder) {
            for file in files.flatten() {
                let path = file.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let Some(id) = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .filter(|id| valid_id(id))
                    .map(str::to_owned)
                else {
                    continue;
                };
                if PENDING.lock().ok().is_some_and(|p| p.contains(&id)) {
                    continue;
                }
                let value = fs::read(&path)
                    .ok()
                    .filter(|b| b.len() <= 4200000)
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .filter(|v| valid_payload(&id, v));
                let Some(value) = value else { continue };
                if let Ok(mut values) = RESULTS.lock() {
                    values.entry(id.clone()).or_insert(value);
                }
                schedule_open(&app, &id);
            }
        }
        std::thread::sleep(Duration::from_millis(180));
    });
}

fn mode(window: &WebviewWindow) -> Option<String> {
    RESULTS.lock().ok()?.get(window.label())?["mode"]
        .as_str()
        .map(str::to_owned)
}
fn geometry_name(mode: &str) -> &'static str {
    match mode {
        "dynamic" => "dynamic",
        "ocr_only" => "ocr_only",
        _ => "translation",
    }
}
fn geometry_path(mode: &str) -> Result<std::path::PathBuf, String> {
    Ok(crate::root()?
        .join("data")
        .join(format!("window-{}.json", geometry_name(mode))))
}
fn stored_geometry_path(data: &std::path::Path, mode: &str) -> Option<std::path::PathBuf> {
    let canonical = data.join(format!("window-{}.json", geometry_name(mode)));
    if canonical.is_file() {
        return Some(canonical);
    }
    // Migrate the former per-task translation files using the most recently closed task.
    let legacy: &[&str] = if geometry_name(mode) == "translation" {
        &["text", "ocr", "selection"]
    } else {
        &[]
    };
    legacy
        .iter()
        .map(|name| data.join(format!("window-{name}.json")))
        .filter(|p| p.is_file())
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}
fn restore_geometry(window: &WebviewWindow) -> Result<bool, String> {
    let Some(mode) = mode(window) else {
        return Ok(false);
    };
    let Some(path) = stored_geometry_path(&crate::root()?.join("data"), &mode) else {
        return Ok(false);
    };
    let v = fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let Some(v) = v else { return Ok(false) };
    let minimum = minimum_size(crate::result_options::current(window.label())["immersive"] == true);
    let w = v["width"]
        .as_f64()
        .unwrap_or(640.0)
        .clamp(minimum.0, 1800.0);
    let h = v["height"]
        .as_f64()
        .unwrap_or(360.0)
        .clamp(minimum.1, 1200.0);
    window
        .set_size(tauri::LogicalSize::new(w, h))
        .map_err(|e| e.to_string())?;
    if let (Some(x),Some(y))=(v["x"].as_i64().and_then(|n|i32::try_from(n).ok()),v["y"].as_i64().and_then(|n|i32::try_from(n).ok())) {
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    } else {
        let _ = window.center();
    }
    crate::window_visibility::ensure_visible(window)?;
    if let Ok(mut touched) = GEOMETRY_TOUCHED.lock() {
        touched.insert(window.label().into());
    }
    Ok(true)
}
pub fn save_geometry(window: &tauri::Window) {
    use tauri::Manager;
    if let Some(w) = window.get_webview_window(window.label()) {
        save_webview_geometry(&w);
    }
}
pub fn save_webview_geometry(w: &WebviewWindow) {
    if !READY.lock().ok().is_some_and(|ready|ready.contains(w.label())) {return;}
    let Some(mode) = mode(w) else { return };
    if !crate::config::read()
        .ok()
        .is_some_and(|c| c["remember_result_geometry"].as_bool().unwrap_or(false))
    {
        return;
    }
    if let (Ok(size), Ok(pos), Ok(scale)) = (w.inner_size(), w.outer_position(), w.scale_factor()) {
        let v = serde_json::json!({"width":size.width as f64/scale,"height":size.height as f64/scale,"x":pos.x,"y":pos.y});
        if let Ok(p) = geometry_path(&mode) {
            let _ = crate::config::atomic(&p, &v);
        }
    }
}
pub fn save_all_geometry(app: &tauri::AppHandle) {
    use tauri::Manager;
    let mut windows = app.webview_windows().into_iter().collect::<Vec<_>>();
    windows.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, window) in windows {
        save_webview_geometry(&window);
    }
}
pub fn outside_focus(window: &tauri::Window) {
    if valid_id(window.label())
        && mode_is_not_dynamic(window.label())
        && crate::config::read()
            .ok()
            .is_some_and(|c| c["close_on_outside_click"].as_bool().unwrap_or(false))
        && !window.is_always_on_top().unwrap_or(true)
    {
        save_geometry(window);
        let _ = window.close();
    }
}

fn mode_is_not_dynamic(label: &str) -> bool {
    RESULTS
        .lock()
        .ok()
        .and_then(|v| v.get(label).cloned())
        .is_none_or(|v| v["mode"] != "dynamic")
}
#[cfg(test)]
mod tests {
    #[test]
    fn geometry_is_shared_within_translation_but_independent_across_popup_types() {
        use super::*;
        let data = std::env::temp_dir().join(format!("paperbridge-geometry-test-{}", crate::id()));
        std::fs::create_dir_all(&data).unwrap();
        let translation = data.join("window-translation.json");
        let dynamic = data.join("window-dynamic.json");
        let ocr = data.join("window-ocr_only.json");
        for (path, x) in [(&translation, 10), (&dynamic, 20), (&ocr, 30)] {
            crate::config::atomic(path, &serde_json::json!({"x":x,"width":640})).unwrap();
        }
        for mode in ["text", "selection", "ocr"] {
            assert_eq!(stored_geometry_path(&data, mode).unwrap(), translation);
        }
        assert_eq!(stored_geometry_path(&data, "dynamic").unwrap(), dynamic);
        assert_eq!(stored_geometry_path(&data, "ocr_only").unwrap(), ocr);
        // The next window reads the final close's snapshot for its type.
        crate::config::atomic(&dynamic, &serde_json::json!({"x":222,"width":777})).unwrap();
        let restored: serde_json::Value = serde_json::from_slice(
            &std::fs::read(stored_geometry_path(&data, "dynamic").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(restored["x"], 222);
        assert_eq!(restored["width"], 777);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(&translation).unwrap())
                .unwrap()["x"],
            10
        );
        for path in [translation, dynamic, ocr] {
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_dir(data).unwrap();
    }
    #[test]
    fn directly_opened_ocr_window_is_idle_and_uses_the_ocr_engine() {
        let c = crate::config::defaults();
        let v = super::empty_popup("ocr_only", &c).unwrap();
        assert_eq!(v["engine"], "RapidOCR");
        assert_eq!(v["mode"], "ocr_only");
        assert_eq!(v["ocr_pending"], false);
        assert_eq!(v["source"], "");
        assert!(super::empty_popup("other", &c).is_err());
    }
    use super::*;
    #[test]
    fn a_retry_cannot_replace_a_newer_screenshot() {
        let id = "result-cccccccccccccccccccccccccccccccc";
        RESULTS.lock().unwrap().insert(id.into(), serde_json::json!({"id":id,"mode":"ocr_only","source":"new image text","translated":"","source_code":"en","target_code":"zh","engine":"RapidOCR","ocr_image_token":"new-image","job_revision":8}));
        assert!(
            replace_input_for_image(id, serde_json::json!({"source":""}), Some("old-image"))
                .is_err()
        );
        assert_eq!(payload(id).unwrap()["source"], "new image text");
        assert_eq!(payload(id).unwrap()["job_revision"], 8);
        forget(id);
    }
}

fn minimum_size(immersive: bool) -> (f64, f64) {
    if immersive {
        (200.0, 120.0)
    } else {
        (200.0, 220.0)
    }
}
pub fn set_immersive_constraints(window: &WebviewWindow, immersive: bool) -> Result<(), String> {
    let minimum = minimum_size(immersive);
    let (width,height)=crate::window_visibility::set_minimum(window,minimum.0,minimum.1)?;
    let factor = window.scale_factor().map_err(|e| e.to_string())?;
    let size = window.inner_size().map_err(|e| e.to_string())?;
    let current = (size.width as f64 / factor, size.height as f64 / factor);
    if current.0 < width || current.1 < height {
        window
            .set_size(tauri::LogicalSize::new(
                current.0.max(width),
                current.1.max(height),
            ))
            .map_err(|e| e.to_string())?;
    }
    crate::window_visibility::ensure_visible(window)
}
#[tauri::command]
pub fn result_toolbar_constraints(
    window: WebviewWindow,
    minimum_width: f64,
    immersive: bool,
) -> Result<(), String> {
    if !active(window.label()) || !minimum_width.is_finite() {
        return Err("无效窗口".into());
    }
    if (crate::result_options::current(window.label())["immersive"] == true) != immersive {
        return Ok(());
    }
    let (_, height) = minimum_size(immersive);
    let width = if immersive {
        200.0
    } else {
        minimum_width.clamp(200.0, 4096.0)
    };
    let (width,height)=crate::window_visibility::set_minimum(&window,width,height)?;
    if !window.is_maximized().unwrap_or(false) {
        let factor = window.scale_factor().map_err(|e| e.to_string())?;
        let size = window.inner_size().map_err(|e| e.to_string())?;
        if size.width as f64 / factor + 0.5 < width {
            window
                .set_size(tauri::LogicalSize::new(
                    width,
                    (size.height as f64 / factor).max(height),
                ))
                .map_err(|e| e.to_string())?;
        }
    }
    crate::window_visibility::ensure_visible(&window)
}
#[tauri::command]
pub fn result_set_shadow(window: WebviewWindow, enabled: bool) -> Result<(), String> {
    if !active(window.label()) {
        return Err("无效窗口".into());
    }
    crate::popup_frame::set_shadow(&window, enabled)
}
