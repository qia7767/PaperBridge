use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{atomic::{AtomicBool, Ordering}, LazyLock, Mutex},
};
use tauri::{Emitter, Manager};
static TRAY_SETTINGS_PENDING: AtomicBool = AtomicBool::new(false);

pub fn request_from_tray(app: &tauri::AppHandle) {
    TRAY_SETTINGS_PENDING.store(true, Ordering::Release);
    let _ = app.emit_to("main", "open-settings", ());
}

// Show the main window only after its settings dialog has been rendered.
#[tauri::command]
pub fn tray_settings(window: tauri::WebviewWindow, ready: bool) -> Result<bool, String> {
    if window.label() != "main" {
        return Err("设置页面无效".into());
    }
    if !ready {
        return Ok(TRAY_SETTINGS_PENDING.load(Ordering::Acquire));
    }
    if !TRAY_SETTINGS_PENDING.swap(false, Ordering::AcqRel) {
        return Ok(false);
    }
    window.unminimize().map_err(|e| e.to_string())?;
    window.show().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    Ok(true)
}

static VIEWS: LazyLock<Mutex<HashMap<String, Value>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
pub fn page_values(page: &str, values: &Value) -> Result<Value, String> {
    let mut out = json!({});
    match page {
        "windows" => {
            if let Some(styles) = values.get("result_styles") {
                out["result_styles"] = crate::popup_style::clean(styles);
            }
            if let Some(toolbar) = values.get("result_toolbar") {
                out["result_toolbar"] = crate::toolbar::clean(toolbar)?;
            }
            if let Some(widths) = values.get("result_toolbar_preview_widths") {
                out["result_toolbar_preview_widths"] = crate::toolbar::preview_widths(widths);
            }
        }
        "tools" | "shortcuts" | "dynamic" | "providers" => {
            let fields: Value =
                serde_json::from_str(include_str!("../../web/settings-page-fields.json")).unwrap();
            for key in fields[page].as_object().unwrap().keys() {
                if let Some(v) = values.get(key).filter(|v| {
                    v.is_boolean() || v.is_number() || v.as_str().is_some_and(|s| s.len() <= 200)
                }) {
                    out[key] = v.clone();
                }
            }
        }
        _ => return Err("设置页面无效".into()),
    }
    Ok(out)
}
fn normalize(page: &str, view: Value) -> Result<Value, String> {
    Ok(
        json!({"page":page,"values":page_values(page,&view["values"])?,"scrollTop":view["scrollTop"].as_f64().filter(|n| n.is_finite()).unwrap_or(0.0).clamp(0.0,100000.0),"kind":match view["kind"].as_str(){Some("ocr_only")=>"ocr_only",Some("dynamic")=>"dynamic",_=>"translation"},"previewWidth":view["previewWidth"].as_u64().unwrap_or(640).clamp(460,1600)}),
    )
}
pub fn emit_saved(app: &tauri::AppHandle, saved: &Value, changed: &Value) {
    for page in ["windows", "tools", "shortcuts", "dynamic", "providers"] {
        if page_values(page, changed)
            .ok()
            .and_then(|v| v.as_object().map(|o| !o.is_empty()))
            .unwrap_or(false)
        {
            if let Ok(values) = page_values(page, saved) {
                let _ = app.emit("settings-page-saved", json!({"page":page,"values":values}));
            }
        }
    }
}
#[tauri::command]
pub fn settings_window_view(window: tauri::WebviewWindow) -> Result<Value, String> {
    VIEWS
        .lock()
        .map_err(|_| "设置窗口状态锁定")?
        .get(window.label())
        .cloned()
        .ok_or("设置页面无效".into())
}
#[tauri::command]
pub async fn open_settings_window(
    app: tauri::AppHandle,
    page: String,
    view: Option<Value>,
) -> Result<(), String> {
    let view = normalize(&page, view.unwrap_or(json!({})))?;
    let label = format!("settings-{page}");
    VIEWS
        .lock()
        .map_err(|_| "设置窗口状态锁定")?
        .insert(label.clone(), view.clone());
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(&label) {
            let _ = w.emit("settings-window-view", &view);
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return;
        }
        let title = match page.as_str() {
            "providers" => "研译 · 翻译与 OCR",
            "windows" => "研译 · 小窗工具栏",
            "shortcuts" => "研译 · 快捷键",
            "dynamic" => "研译 · 实时翻译设置",
            _ => "研译 · 更多功能",
        };
        if let Err(e) = tauri::WebviewWindowBuilder::new(
            &handle,
            &label,
            tauri::WebviewUrl::App(format!("settings-{page}.html").into()),
        )
        .title(crate::localization::text(title))
        .inner_size(940.0, 680.0)
        .min_inner_size(680.0, 440.0)
        .decorations(false)
        .shadow(true)
        .data_directory(crate::root().unwrap().join("webview-data"))
        .build()
        {
            let _ = handle.emit("runtime-error", format!("无法打开设置窗口：{e}"));
        }
    })
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn settings_window_action(window: tauri::WebviewWindow, action: String) -> Result<(), String> {
    if ![
        "settings-windows",
        "settings-tools",
        "settings-shortcuts",
        "settings-dynamic",
        "settings-providers",
    ]
    .contains(&window.label())
    {
        return Err("设置页面无效".into());
    }
    match action.as_str() {
        "close" => window.hide(),
        "minimize" => window.minimize(),
        "maximize" => {
            if window.is_maximized().map_err(|e| e.to_string())? {
                window.unmaximize()
            } else {
                window.maximize()
            }
        }
        "drag" => window.start_dragging(),
        _ => return Err("无效窗口操作".into()),
    }
    .map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_detached_settings_page_has_compiled_event_permissions() {
        let source:Value=serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        let generated:Value=serde_json::from_str(include_str!("../gen/schemas/capabilities.json")).unwrap();
        let manifest:Value=serde_json::from_str(include_str!("../gen/schemas/acl-manifests.json")).unwrap();
        let fields:Value=serde_json::from_str(include_str!("../../web/settings-page-fields.json")).unwrap();
        for page in fields.as_object().unwrap().keys().map(String::as_str).chain(std::iter::once("windows")) {
            let label=format!("settings-{page}");
            for capability in [&source,&generated["main-window"]] {
                assert!(capability["windows"].as_array().unwrap().iter().any(|v|v==&label),"Missing capability for {label}");
                assert!(capability["permissions"].as_array().unwrap().iter().any(|v|v=="core:default"));
            }
        }
        assert!(manifest["core"]["default_permission"]["permissions"].as_array().unwrap().iter().any(|v|v=="core:event:default"));
        let events=manifest["core:event"]["default_permission"]["permissions"].as_array().unwrap();
        for permission in ["allow-listen","allow-unlisten"] {assert!(events.iter().any(|v|v==permission));}
    }
    #[test]
    fn detached_pages_only_transfer_their_settings_and_bounded_navigation() {
        let v=normalize("tools",json!({"values":{"theme":"dark","api_presets":[{"key":"private"}],"hymt_model_id":"private","clipboard_interval":500},"scrollTop":-10})).unwrap();
        assert_eq!(
            v["values"],
            json!({"theme":"dark","clipboard_interval":500})
        );
        assert_eq!(v["scrollTop"], 0.0);
        assert!(normalize("other", json!({})).is_err());
        let v=normalize("windows",json!({"values":{"result_toolbar":{},"theme":"dark"},"kind":"dynamic","previewWidth":90000})).unwrap();
        assert_eq!(v["kind"], "dynamic");
        assert_eq!(v["previewWidth"], 1600);
        assert!(v["values"].get("theme").is_none());
        let v=normalize("providers",json!({"values":{"ocr_engine":"PaddleOCR-VL-1.8","paddleocr_vl_model_id":"gguf-q4_k_m","paddleocr_vl_cpu_threads":3,"ocr_model_release_policy":"idle","ocr_model_idle_minutes":0,"theme":"dark","api_presets":[{"key":"private"}]}})).unwrap();
        assert_eq!(v["values"],json!({"ocr_engine":"PaddleOCR-VL-1.8","paddleocr_vl_model_id":"gguf-q4_k_m","paddleocr_vl_cpu_threads":3,"ocr_model_release_policy":"idle","ocr_model_idle_minutes":0}));
    }
}
