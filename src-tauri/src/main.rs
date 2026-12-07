#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![recursion_limit = "256"]
use tauri::Manager;
mod api_presets;
mod capture;
mod capture_visibility;
#[cfg(feature = "test-harness")]
mod capture_visibility_probe;
mod clipboard;
mod color_pick;
mod config;
mod diagnostic_window;
mod documents;
mod dynamic;
#[cfg(windows)]
mod edit_menu;
mod glossary;
mod history_window;
mod hymt_models;
mod inference;
mod install_jobs;
mod interaction_timing;
mod local_devices;
mod localization;
mod model_lifecycle;
mod model_manager;
mod model_tools;
mod native_ocr;
mod paddleocr_vl;
mod paddleocr_gguf;
mod popup_style;
mod popup_frame;
mod providers;
mod result_inputs;
mod result_options;
mod result_windows;
mod settings_history;
mod settings_window;
#[cfg(windows)]
mod startup;
#[path = "desktop.rs"]
mod system;
mod terms_window;
#[cfg(feature = "test-harness")]
mod test_harness;
mod toolbar;
mod translation_context;
mod window_geometry;
mod window_visibility;
#[path = "platform/windows_packages.rs"]
mod windows_packages;
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use tauri::Emitter;
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
fn id() -> String {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!(
        "{:032x}",
        (n << 32) | (SEQUENCE.fetch_add(1, Ordering::Relaxed) as u128 & 0xffffffff)
    )
}
fn root() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("PAPERBRIDGE_DATA_ROOT") {
        return Ok(PathBuf::from(p));
    }
    std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .map(|p| p.to_owned())
        .ok_or("找不到程序目录".into())
}
fn read_settings() -> Result<Value, String> {
    {
        let mut v = config::public()?;
        v["runtime_hotkeys"] = system::hotkey_status();
        v["platform"] = json!({"os":std::env::consts::OS,"windows_ocr":cfg!(windows),"tesseract_resident":native_ocr::tesseract_available(),"screenshot":"xcap","hotkeys":"tauri-global-shortcut","clipboard":"arboard"});
        Ok(v)
    }
}
#[tauri::command]
async fn get_settings() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(read_settings)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn open_author_page() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| system::open_external("https://github.com/qia7767/"))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
fn hotkeys() -> Result<Value, String> {
    let c = config::read()?;
    Ok(json!({"screenshot":c["translate_hotkey"],"selection":c["translate_selection_hotkey"]}))
}
#[tauri::command]
fn set_window_appearance(window: tauri::WebviewWindow, theme: String) {
    if window.label().starts_with("capture-") || window.label().starts_with("region-") {
        return;
    }
    let _ = window.set_theme(Some(if theme == "dark" {
        tauri::Theme::Dark
    } else {
        tauri::Theme::Light
    }));
    if window.label().starts_with("result-") { let _ = popup_frame::refresh(&window); }
}
#[tauri::command]
async fn save_settings(values: Value) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let changed=values.clone();
        config::save(values)?;
        if let Some(app) = system::APP.get() {
            let appearance = config::read()?;
            settings_window::emit_saved(app,&appearance,&changed);
            let _ = app.emit("appearance-changed", json!({"theme":appearance["theme"],"font_size":appearance["font_size"]}));
            let _ = app.emit(
                "clipboard-watch-settings",
                json!({"interval":appearance["clipboard_interval"]}),
            );
            let _=app.emit("capture-style-changed",json!({"capture_line_style":appearance["capture_line_style"],"capture_line_color":appearance["capture_line_color"],"capture_line_width":appearance["capture_line_width"]}));
            let _ = app.emit(
                "result-settings",
                json!({"result_toolbar":appearance["result_toolbar"],"result_styles":appearance["result_styles"],"dynamic_refresh_shortcut":appearance["dynamic_refresh_shortcut"],"sentence_highlight_enabled":appearance["sentence_highlight_enabled"],"sentence_highlight_color":appearance["sentence_highlight_color"]}),
            );
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn translate(
    window: tauri::WebviewWindow,
    text: String,
    source: String,
    target: String,
    engine: Option<String>,
    auto_copy: Option<bool>,
    library: Option<String>,
    force: Option<bool>,
) -> Result<String, String> {
    let session = window
        .label()
        .starts_with("result-")
        .then(|| window.label().to_owned());
    tauri::async_runtime::spawn_blocking(move || {
        inference::translate_with_session(
            &text,
            &source,
            &target,
            engine.as_deref(),
            auto_copy.unwrap_or(false),
            library.as_deref(),
            force.unwrap_or(false),
            session.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn copy_text(text: String) -> Result<(), String> {
    if text.len() > 6000000 {
        return Err("文本过长".into());
    }
    tauri::async_runtime::spawn_blocking(move || system::copy_text(&text))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn history(
    kind: String,
    page: Option<usize>,
    page_size: Option<usize>,
    source_language: Option<String>,
    target_language: Option<String>,
    query: Option<String>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        config::history_page(
            &kind,
            page.unwrap_or(1),
            page_size.unwrap_or(20),
            &source_language.unwrap_or_default(),
            &target_language.unwrap_or_default(),
            &query.unwrap_or_default(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn models(
    action: String,
    pair: Option<Vec<String>>,
    refresh: Option<bool>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        inference::models(&action, pair, refresh.unwrap_or(false))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn prepare_provider(provider: String, profile: Value, key: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || providers::prepare(&provider, &profile, &key))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn perform_action(
    action: String,
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let _ = window;
    tauri::async_runtime::spawn_blocking(move || capture::dispatch(&app, &action))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn diagnostics() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(diagnostics_snapshot)
        .await
        .map_err(|e| e.to_string())?
}
fn diagnostics_snapshot() -> Result<Value, String> {
    let c = config::public()?;
    Ok(
        json!({"version":env!("CARGO_PKG_VERSION"),"architecture":"Tauri + portable Rust desktop + independent inference runtime","screenshot":"xcap","global_hotkeys":"tauri-plugin-global-shortcut","clipboard":"arboard","credentials":"keyring","chinese_conversion":"zhconv OpenCC","data_directory":root()?,"runtime_installed":system::runtime_path()?.exists(),"hymt_installed":inference::hymt_installed(),"hymt3_installed":inference::hymt_installed_for("hymt3"),"translator_engine":c["translator_engine"],"ocr_engine":c["ocr_engine"],"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"model_states":model_lifecycle::snapshot(),"hotkeys":system::hotkey_status()}),
    )
}
#[tauri::command]
async fn data_action(action: String, kind: Option<String>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || match action.as_str() {
        "clear_history" => {
            config::clear_history(kind.as_deref().unwrap_or("translation"))?;
            Ok(json!({"ok":true}))
        }
        "export_history" | "export_settings" | "export_diagnostics" => {
            let v = if action == "export_history" {
                config::history(kind.as_deref().unwrap_or("translation"))?
            } else if action == "export_settings" {
                config::public()?
            } else {
                diagnostics_snapshot()?
            };
            let path = rfd::FileDialog::new()
                .set_file_name(format!(
                    "paperbridge-{}.json",
                    kind.as_deref().unwrap_or(&action)
                ))
                .add_filter("JSON", &["json"])
                .save_file()
                .ok_or("已取消")?;
            config::atomic(&path, &v)?;
            Ok(json!({"path":path}))
        }
        "import_settings" => {
            let file = rfd::FileDialog::new()
                .add_filter("JSON", &["json"])
                .pick_file()
                .ok_or("已取消")?;
            let bytes = fs::read(&file).map_err(|e| e.to_string())?;
            if bytes.len() > 1000000 {
                return Err("设置文件过大".into());
            }
            let imported: Value = serde_json::from_slice(&bytes).map_err(|_| "设置文件格式无效")?;
            config::import(imported)?;
            Ok(json!({"ok":true}))
        }
        "clear_cache" => {
            let path = root()?.join("data/translation-cache.json");
            config::atomic(&path, &json!({}))?;
            Ok(json!({"ok":true}))
        }
        _ => Err("数据操作无效".into()),
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn default_settings() -> Value {
    config::defaults()
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if windows_packages::dispatch(&args) {
        return;
    }
    #[cfg(feature = "test-harness")]
    if test_harness::handle(&args) {
        return;
    }
    #[cfg(not(feature = "test-harness"))]
    if args.get(1).is_some_and(|s| s == "--core-request") {
        if args.len() == 4 {
            let _ = config::atomic(
                &PathBuf::from(&args[3]),
                &json!({"ok":false,"error":"此构建未启用开发测试接口"}),
            );
        }
        return;
    }
    let c = config::read().unwrap_or_else(|_| config::defaults());
    let hidden = args.iter().any(|a| a == "--results-host")
        || (args.iter().any(|a| a == "--startup")
            && c["start_minimized"].as_bool().unwrap_or(false));
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            use tauri::Manager;
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(system::hotkey_event)
                .build(),
        );
    #[cfg(not(windows))]
    let builder = builder.plugin(tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        Some(vec!["--startup"]),
    ));
    let app = builder
        .setup(move |app| {
            let dir = root().map_err(std::io::Error::other)?.join("webview-data");
            fs::create_dir_all(&dir)?;
            let config = app
                .config()
                .app
                .windows
                .first()
                .ok_or_else(|| std::io::Error::other("缺少窗口配置"))?;
            tauri::WebviewWindowBuilder::from_config(app, config)?
                .title(localization::text("研译"))
                .data_directory(dir)
                .visible(false)
                .build()?;
            if let Some(window) = app.get_webview_window("main") {
                window_geometry::restore(&window);
                let _ = window_visibility::ensure_visible(&window);
                if !hidden { let _ = window.show(); }
            }
            result_windows::start(app.handle().clone());
            let shortcut_app = app.handle().clone();
            std::thread::spawn(move || {
                if let Err(e) = system::start_hotkeys(shortcut_app.clone()) {
                    let _ = shortcut_app.emit("runtime-error", e);
                }
            });
            tauri::async_runtime::spawn_blocking(|| {
                if let Err(e) = glossary::prepare_folder() {
                    if let Some(app) = system::APP.get() {
                        let _ = app.emit("runtime-error", e);
                    }
                }
            });
            inference::sync_preload(&crate::config::read().unwrap_or_default());
            model_lifecycle::start_cleanup();
            use tauri::{
                menu::MenuBuilder,
                tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
            };
            let menu = MenuBuilder::new(app)
                .text("show", localization::text("打开研译"))
                .text("settings", localization::text("设置"))
                .text("screenshot", localization::text("截图翻译"))
                .text("selection", localization::text("翻译选中文字"))
                .separator()
                .text("exit", localization::text("退出"))
                .build()?;
            let mut tray = TrayIconBuilder::with_id("paperbridge-tray")
                .tooltip(localization::text("研译"))
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        }
                    ) {
                        if let Some(window) = tray.app_handle().get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                })
                .on_menu_event(|app, e| {
                    if e.id.as_ref() == "exit" {
                        app.exit(0)
                    } else if e.id.as_ref() == "settings" {
                        settings_window::request_from_tray(app);
                    } else if e.id.as_ref() == "show" {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    } else {
                        let app = app.clone();
                        let action = if e.id.as_ref() == "show" {
                            "toggle".to_owned()
                        } else {
                            e.id.as_ref().to_owned()
                        };
                        std::thread::spawn(move || {
                            let _ = capture::dispatch(&app, &action);
                        });
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            #[cfg(feature = "test-harness")]
            if std::env::var_os("PAPERBRIDGE_DATA_ROOT").is_some() {
                if let Some(path) = std::env::var_os("PAPERBRIDGE_ACTIONS_PROBE") {
                    capture_visibility_probe::start_actions(app.handle().clone(), path.into());
                }
                if let Some(path) = std::env::var_os("PAPERBRIDGE_CAPTURE_PROBE") {
                    capture_visibility_probe::start(app.handle().clone(), path.into());
                }
                if let Some(path) = std::env::var_os("PAPERBRIDGE_OCR_FLOW_PROBE") {
                    capture_visibility_probe::start_ocr(app.handle().clone(), path.into());
                }
                if let Some(path) = std::env::var_os("PAPERBRIDGE_I18N_PROBE") {
                    capture_visibility_probe::start_i18n(app.handle().clone(), path.into());
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                window_geometry::save(window);
                api.prevent_close();
                if config::read()
                    .ok()
                    .is_some_and(|c| c["close_behavior"] == "exit")
                {
                    window.app_handle().exit(0);
                } else {
                    let _ = window.hide();
                }
            }
            tauri::WindowEvent::CloseRequested { api, .. }
                if [
                    "models",
                    "terms",
                    "history",
                    "settings-windows",
                    "settings-tools",
                    "settings-shortcuts",
                    "settings-dynamic",
                    "settings-providers",
                ]
                .contains(&window.label()) =>
            {
                // Keep the webview and its sequential install queue alive in the background.
                api.prevent_close();
                if window.label() == "models" {
                    model_manager::notify_background(window.app_handle(), false);
                }
                let _ = window.hide();
            }
            tauri::WindowEvent::CloseRequested { .. } => {
                result_windows::save_geometry(window);
            }
            tauri::WindowEvent::Focused(false) => {
                window_geometry::schedule_save(window);
                result_windows::outside_focus(window);
            }
            tauri::WindowEvent::Focused(true) => {
                if let Some(w)=window.get_webview_window(window.label()){let _=window_visibility::ensure_visible(&w);}
                dynamic::focused(window.label());
            }
            tauri::WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(w)=window.get_webview_window(window.label()){let _=window_visibility::ensure_visible(&w);}
            }
            tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {
                window_geometry::schedule_save(window);
                result_windows::geometry_changed(window);
                dynamic::region_geometry(window);
            }
            tauri::WindowEvent::Destroyed => {
                window_geometry::forget(window.label());
                window_visibility::forget(window.label());
                dynamic::window_closed(window.app_handle(), window.label());
                result_windows::dismiss(window.label());
                capture::forget(window.label());
                color_pick::forget(window.label());
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            open_author_page,
            default_settings,
            hotkeys,
            save_settings,
            set_window_appearance,
            glossary::glossary_action,
            terms_window::terms_window_view,
            terms_window::open_terms_window,
            settings_window::open_settings_window,
            settings_window::settings_window_view,
            settings_window::settings_window_action,
            settings_window::tray_settings,
            settings_history::settings_history_action,
            terms_window::terms_window_action,
            history_window::open_history_window,
            history_window::history_window_action,
            popup_style::popup_style_action,
            color_pick::pick_screen_color,
            color_pick::color_pick_frame,
            color_pick::color_pick_finish,
            translate,
            copy_text,
            history,
            models,
            prepare_provider,
            perform_action,
            result_windows::result_presented,
            diagnostics,
            diagnostic_window::open_diagnostics,
            data_action,
            model_tools::model_tool,
            install_jobs::install_job_state,
            install_jobs::install_job_control,
            model_lifecycle::model_states,
            api_presets::save_api_preset,
            api_presets::copy_api_preset,
            api_presets::reorder_api_presets,
            api_presets::remove_api_preset,
            model_manager::open_model_manager,
            model_manager::model_manager_view,
            model_manager::model_window_action,
            model_manager::model_inventory,
            hymt_models::hymt_options,
            paddleocr_vl::paddleocr_options,
            model_manager::remove_model,
            model_manager::save_provider,
            model_manager::remove_provider_key,
            model_lifecycle::model_control,
            window_geometry::reset_window_geometry,
            window_geometry::drag_window,
            result_windows::get_result,
            result_windows::result_ready,
            result_inputs::result_paste_image,
            result_inputs::result_recognize_image,
            result_inputs::result_set_ocr_engine,
            result_inputs::main_paste_image,
            result_inputs::result_watch_clipboard,
            result_inputs::result_poll_clipboard,
            result_windows::result_pin,
            result_options::result_save_options,
            result_windows::result_close,
            result_windows::result_fit,
            result_windows::result_window_action,
            result_windows::result_toolbar_constraints,
            result_windows::result_set_shadow,
            result_windows::open_translator,
            result_windows::open_popup_type,
            capture::get_capture,
            capture::cancel_capture,
            capture::submit_capture,
            interaction_timing::interaction_timing,
            dynamic::dynamic_state,
            dynamic::dynamic_control,
            dynamic::dynamic_region_action,
            documents::document_open,
            documents::document_load,
            documents::document_workspaces,
            documents::document_translate,
            documents::document_cancel,
            documents::document_export,
            documents::document_update,
            documents::document_remove,
            documents::open_documents
        ])
        .build(tauri::generate_context!())
        .expect("无法启动研译");
    app.run(|app, event| {
        if matches!(&event, tauri::RunEvent::ExitRequested { .. }) {
            result_windows::save_all_geometry(app);
        }
        if let tauri::RunEvent::Exit = event {
            capture::shutdown(app);
            model_lifecycle::cancel_all();
            system::stop_children();
            result_options::close_all();
            inference::shutdown();
            system::shutdown();
        }
    });
}
