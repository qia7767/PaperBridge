use serde_json::Value;
use std::sync::LazyLock;
use tauri::{Emitter, Manager};

static MESSAGES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../web/messages.json"))
        .expect("valid interface catalogue")
});
pub fn supported(language: &str) -> bool {
    matches!(language, "zh" | "zht" | "en" | "ja")
}
pub fn for_language(source: &str, language: &str) -> String {
    if language == "zh" {
        return source.into();
    }
    MESSAGES[source][language]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| source.into())
}
pub fn text(source: &str) -> String {
    let c = crate::config::read().unwrap_or_default();
    for_language(source, c["interface_language"].as_str().unwrap_or("zh"))
}
pub fn changed(language: &str) {
    let Some(app) = crate::system::APP.get() else {
        return;
    };
    let _ = app.emit(
        "interface-language-changed",
        serde_json::json!({"language":language}),
    );
    let language = language.to_string();
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        for (label, window) in handle.webview_windows() {
            let source = match label.as_str() {
                "main" => "研译",
                "models" => "研译 · 模型管理",
                "terms" => "研译 · 词库",
                "history" => "研译 · 历史记录",
                "settings-windows" => "研译 · 小窗工具栏",
                "settings-tools" => "研译 · 更多功能",
                "settings-shortcuts" => "研译 · 快捷键",
                "settings-dynamic" => "研译 · 实时翻译设置",
                "settings-providers" => "研译 · 翻译与 OCR",
                "documents" => "研译 · 文档翻译",
                "diagnostics" => "研译 · 诊断信息",
                name if name.starts_with("capture-") => "研译 · 选择截图区域",
                name if name.starts_with("region-") => "研译 · 实时识别区域",
                name if name.starts_with("result-") => match crate::result_windows::payload(name)
                    .ok()
                    .and_then(|v| v["mode"].as_str().map(str::to_owned))
                    .as_deref()
                {
                    Some("ocr_only") => "研译 · 截图识字",
                    Some("ocr") => "研译 · 截图翻译",
                    Some("dynamic") => "研译 · 实时翻译",
                    Some("selection") => "研译 · 划词翻译",
                    _ => "研译 · 文本翻译",
                },
                _ => continue,
            };
            let _ = window.set_title(&for_language(source, &language));
        }
        if let Some(tray) = handle.tray_by_id("paperbridge-tray") {
            if let Ok(menu) = tauri::menu::MenuBuilder::new(&handle)
                .text("show", for_language("打开研译", &language))
                .text("settings", for_language("设置", &language))
                .text("screenshot", for_language("截图翻译", &language))
                .text("selection", for_language("翻译选中文字", &language))
                .separator()
                .text("exit", for_language("退出", &language))
                .build()
            {
                let _ = tray.set_menu(Some(menu));
            }
            let _ = tray.set_tooltip(Some(for_language("研译", &language)));
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_the_four_interface_languages() {
        for l in ["zh", "zht", "en", "ja"] {
            assert!(supported(l));
        }
        assert!(!supported("fr"));
    }
    #[test]
    fn catalogue_preserves_names_and_placeholders() {
        for (source, values) in MESSAGES.as_object().unwrap() {
            for lang in ["en", "zht", "ja"] {
                assert!(
                    values[lang].as_str().is_some_and(|v| !v.is_empty()),
                    "missing {lang}: {source}"
                );
            }
            let slots = |s: &str| {
                let mut out = vec![];
                for i in 0..20 {
                    if s.contains(&format!("{{{i}}}")) {
                        out.push(i);
                    }
                }
                out
            };
            for lang in ["en", "zht", "ja"] {
                assert_eq!(
                    slots(source),
                    slots(values[lang].as_str().unwrap()),
                    "placeholder mismatch: {source}"
                );
            }
        }
    }
}
