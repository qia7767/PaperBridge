use tauri::{Emitter, Manager};

#[tauri::command]
pub async fn open_history_window(app: tauri::AppHandle) -> Result<(), String> {
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window("history") {
            let _ = w.emit("history-refresh", ());
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return;
        }
        if let Err(e) = tauri::WebviewWindowBuilder::new(
            &handle,
            "history",
            tauri::WebviewUrl::App("history.html".into()),
        )
        .title(crate::localization::text("研译 · 历史记录"))
        .inner_size(920.0, 660.0)
        .min_inner_size(640.0, 420.0)
        .decorations(false)
        .shadow(true)
        .data_directory(crate::root().unwrap().join("webview-data"))
        .build()
        {
            let _ = handle.emit("runtime-error", format!("无法打开历史记录窗口：{e}"));
        }
    })
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn history_window_action(window: tauri::WebviewWindow, action: String) -> Result<(), String> {
    if window.label() != "history" {
        return Err("无效窗口".into());
    }
    match action.as_str() {
        "minimize" => window.minimize(),
        "maximize" => {
            if window.is_maximized().map_err(|e| e.to_string())? {
                window.unmaximize()
            } else {
                window.maximize()
            }
        }
        "close" => window.hide(),
        "drag" => window.start_dragging(),
        _ => return Err("无效窗口操作".into()),
    }
    .map_err(|e| e.to_string())
}
