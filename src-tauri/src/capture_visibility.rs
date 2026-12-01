//! Hide the main UI on an explicit quick action; keep sampling-time exclusions separate.
use std::sync::Mutex;
use tauri::{Manager, WebviewWindow};
static SAMPLE: Mutex<()> = Mutex::new(());
pub fn hide_main(app: &tauri::AppHandle) -> bool {
    if !crate::config::read()
        .ok()
        .is_some_and(|c| c["hide_on_quick_actions"].as_bool().unwrap_or(true))
    {
        return false;
    }
    let Some(w) = app
        .get_webview_window("main")
        .filter(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
    else {
        return false;
    };
    w.hide().is_ok()
}
pub fn restore_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}
struct VisibleAgain(Vec<WebviewWindow>);
impl Drop for VisibleAgain {
    fn drop(&mut self) {
        for w in &self.0 {
            let _ = w.show();
        }
    }
}
pub fn scene(
    app: &tauri::AppHandle,
    rect: Option<(i32, i32, u32, u32)>,
    exclude: bool,
) -> Result<crate::capture::Frame, String> {
    let _sample = SAMPLE.lock().map_err(|_| "正在截取屏幕")?;
    if !exclude {
        return crate::capture::grab(rect);
    }
    let mut exclusions = Vec::new();
    let mut hidden = VisibleAgain(Vec::new());
    for w in app.webview_windows().into_values() {
        if !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) {
            continue;
        }
        if let Some(exclusion) = crate::system::exclude_capture(&w) {
            exclusions.push(exclusion);
        } else {
            w.hide()
                .map_err(|e| format!("无法在截图中排除研译窗口：{e}"))?;
            hidden.0.push(w);
        }
    }
    crate::system::flush_capture();
    std::thread::sleep(std::time::Duration::from_millis(if hidden.0.is_empty() {
        16
    } else {
        40
    }));
    let frame = crate::capture::grab(rect);
    // Restore visibility before restoring affinity; neither changes saved geometry.
    drop(hidden);
    drop(exclusions);
    crate::system::flush_capture();
    frame
}
