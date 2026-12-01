use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{Emitter, Manager};
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TermsView {
    tab: String,
    query: String,
    scroll_top: f64,
    list_scroll_top: f64,
    page: u32,
    page_size: u32,
    source_language: String,
    target_language: String,
}
impl TermsView {
    fn normalized(mut self) -> Self {
        self.page = self.page.clamp(1, 10_000);
        if ![5, 10, 20, 50, 100].contains(&self.page_size) {
            self.page_size = 20;
        }
        if self.tab != "memories" {
            self.tab = "terms".into();
        }
        self.query = self.query.chars().take(200).collect();
        self.source_language = self.source_language.chars().take(8).collect();
        self.target_language = self.target_language.chars().take(8).collect();
        self.scroll_top = if self.scroll_top.is_finite() {
            self.scroll_top.clamp(0.0, 1_000_000.0)
        } else {
            0.0
        };
        self.list_scroll_top = if self.list_scroll_top.is_finite() {
            self.list_scroll_top.clamp(0.0, 1_000_000.0)
        } else {
            0.0
        };
        self
    }
}
static VIEW: Mutex<Option<TermsView>> = Mutex::new(None);
#[tauri::command]
pub fn terms_window_view() -> Result<TermsView, String> {
    Ok(VIEW
        .lock()
        .map_err(|_| "词库窗口状态锁定")?
        .clone()
        .unwrap_or_default())
}
#[tauri::command]
pub async fn open_terms_window(
    app: tauri::AppHandle,
    view: Option<TermsView>,
) -> Result<(), String> {
    let view = view.unwrap_or_default().normalized();
    *VIEW.lock().map_err(|_| "词库窗口状态锁定")? = Some(view.clone());
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window("terms") {
            let _ = w.emit("terms-window-view", &view);
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return;
        }
        let result = tauri::WebviewWindowBuilder::new(
            &handle,
            "terms",
            tauri::WebviewUrl::App("terms.html".into()),
        )
        .title(crate::localization::text("研译 · 词库"))
        .inner_size(940.0, 720.0)
        .min_inner_size(680.0, 440.0)
        .decorations(false)
        .shadow(true)
        .data_directory(crate::root().unwrap().join("webview-data"))
        .build();
        if let Err(e) = result {
            let _ = handle.emit("runtime-error", format!("无法打开词库窗口：{e}"));
        }
    })
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn terms_window_action(window: tauri::WebviewWindow, action: String) -> Result<(), String> {
    if window.label() != "terms" {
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn view_is_bounded_and_only_restores_navigation() {
        let v = TermsView {
            tab: "memories".into(),
            query: "neutron".into(),
            scroll_top: 100.0,
            list_scroll_top: 15.0,
            page: 3,
            page_size: 50,
            ..Default::default()
        }
        .normalized();
        assert_eq!(v.tab, "memories");
        assert_eq!(v.query, "neutron");
        assert_eq!(v.page, 3);
        assert_eq!(v.page_size, 50);
        let bad = TermsView {
            tab: "bad".into(),
            query: "a".repeat(500),
            scroll_top: f64::NAN,
            list_scroll_top: f64::NAN,
            page: 0,
            page_size: 999,
            ..Default::default()
        }
        .normalized();
        assert_eq!(bad.tab, "terms");
        assert_eq!(bad.query.len(), 200);
        assert_eq!(bad.scroll_top, 0.0);
        assert_eq!(bad.page, 1);
        assert_eq!(bad.page_size, 20);
    }
}
