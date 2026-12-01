use tauri::Manager;
#[tauri::command]
pub async fn open_diagnostics(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("diagnostics") {
        w.show().map_err(|e| e.to_string())?;
        w.set_focus().map_err(|e| e.to_string())?;
        return Ok(());
    }
    tauri::WebviewWindowBuilder::new(
        &app,
        "diagnostics",
        tauri::WebviewUrl::App("diagnostics.html".into()),
    )
    .title(crate::localization::text("研译 · 诊断信息"))
    .inner_size(760.0, 560.0)
    .min_inner_size(560.0, 380.0)
    .theme(Some(tauri::Theme::Light))
    .data_directory(crate::root()?.join("webview-data"))
    .build()
    .map_err(|e| e.to_string())?;
    Ok(())
}
