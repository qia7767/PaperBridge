//! Opt-in native integration probe. Runs only with an explicit isolated test root and output path.
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
fn pause() {
    std::thread::sleep(Duration::from_millis(60));
}
/// Exercise real WebView2 IPC callbacks, rather than calling command implementations directly.
pub fn start_actions(app: tauri::AppHandle, path: std::path::PathBuf) {
    use std::sync::{Arc, Mutex};
    use tauri::Listener;
    let replies = Arc::new(Mutex::new(std::collections::HashMap::<String, Value>::new()));
    let inbox = replies.clone();
    app.listen("paperbridge-action-probe", move |event| {
        if let Ok(value) = serde_json::from_str::<Value>(event.payload()) {
            if let Some(step) = value["step"].as_str() {
                inbox.lock().unwrap().insert(step.into(), value);
            }
        }
    });
    std::thread::spawn(move || {
        let outcome = (|| -> Result<Value, String> {
            std::thread::sleep(Duration::from_millis(700));
            let main = app.get_webview_window("main").ok_or("missing main")?;
            let heartbeat = |window: &tauri::WebviewWindow, step: &str| -> Result<(), String> {
                window.eval(&format!("window.__TAURI__.core.invoke('get_settings').then(()=>window.__TAURI__.event.emit('paperbridge-action-probe',{{step:{},ok:true}}))",json!(step))).map_err(|e|e.to_string())?;
                let deadline = std::time::Instant::now() + Duration::from_secs(5);
                loop {
                    if replies
                        .lock()
                        .unwrap()
                        .get(step)
                        .is_some_and(|v| v["ok"] == true)
                    {
                        return Ok(());
                    }
                    if std::time::Instant::now() > deadline {
                        return Err(format!("UI IPC heartbeat timed out: {step}"));
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            };
            heartbeat(&main, "startup")?;
            let mut rounds = vec![];
            for round in 0..3 {
                let source = format!("UI action probe {round}");
                main.eval(&format!("document.getElementById('input').value={};document.getElementById('open-translator').click()",json!(source))).map_err(|e|e.to_string())?;
                let deadline = std::time::Instant::now() + Duration::from_secs(6);
                let result = loop {
                    if let Some(window) = app.webview_windows().into_values().find(|w| {
                        w.label().starts_with("result-")
                            && crate::result_windows::payload(w.label())
                                .is_ok_and(|p| p["source"] == source)
                    }) {
                        if crate::result_windows::presented_revision(window.label()).is_some() {
                            break window;
                        }
                    }
                    if std::time::Instant::now() > deadline {
                        return Err(format!(
                            "popup from real UI click did not paint: round {round}"
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(20));
                };
                heartbeat(&main, &format!("main-after-popup-{round}"))?;
                result.eval("document.getElementById('toggle-source').click();document.getElementById('pin').click()").map_err(|e|e.to_string())?;
                heartbeat(&result, &format!("popup-controls-{round}"))?;
                result
                    .eval("document.getElementById('window-close').click()")
                    .map_err(|e| e.to_string())?;
                let deadline = std::time::Instant::now() + Duration::from_secs(5);
                while crate::result_windows::active(result.label()) {
                    if std::time::Instant::now() > deadline {
                        return Err("popup close from IPC did not finish".into());
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                heartbeat(&main, &format!("main-after-close-{round}"))?;
                main.eval("document.getElementById('screenshot').click()")
                    .map_err(|e| e.to_string())?;
                let deadline = std::time::Instant::now() + Duration::from_secs(8);
                let overlay = loop {
                    if let Some(window) = app
                        .webview_windows()
                        .into_values()
                        .find(|w| w.label().starts_with("capture-"))
                    {
                        break window;
                    }
                    if std::time::Instant::now() > deadline {
                        return Err("screenshot button did not open capture overlay".into());
                    }
                    std::thread::sleep(Duration::from_millis(20));
                };
                heartbeat(&overlay, &format!("capture-ready-{round}"))?;
                overlay
                    .eval("window.__TAURI__.core.invoke('cancel_capture')")
                    .map_err(|e| e.to_string())?;
                let deadline = std::time::Instant::now() + Duration::from_secs(5);
                while crate::capture::selecting() {
                    if std::time::Instant::now() > deadline {
                        return Err("capture cancellation from IPC did not finish".into());
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                heartbeat(&main, &format!("main-after-capture-{round}"))?;
                rounds.push(json!({"popup_painted":true,"popup_controls":true,"popup_closed":true,"capture_opened":true,"capture_cancelled":true,"main_responsive":true}));
            }
            Ok(json!({"real_webview_ipc":true,"rounds":rounds}))
        })();
        let ok = outcome.is_ok();
        let report = match outcome {
            Ok(result) => json!({"ok":true,"result":result}),
            Err(error) => json!({"ok":false,"error":error}),
        };
        let _ = crate::config::atomic(&path, &report);
        if ok {
            app.exit(0);
        } else {
            std::process::exit(2);
        }
    });
}
/// Verify live interface changes in actual webviews, including native window titles.
pub fn start_i18n(app: tauri::AppHandle, path: std::path::PathBuf) {
    use std::sync::{Arc, Mutex};
    use tauri::Listener;
    let replies = Arc::new(Mutex::new(std::collections::HashMap::<String, Value>::new()));
    let inbox = replies.clone();
    app.listen("paperbridge-i18n-probe", move |event| {
        if let Ok(value) = serde_json::from_str::<Value>(event.payload()) {
            if let Some(label) = value["label"].as_str() {
                inbox.lock().unwrap().insert(label.into(), value);
            }
        }
    });
    std::thread::spawn(move || {
        let outcome = (|| -> Result<Value, String> {
            std::thread::sleep(Duration::from_millis(500));
            let main = app.get_webview_window("main").ok_or("missing main")?;
            main.eval("document.getElementById('input').value='保存'")
                .map_err(|e| e.to_string())?;
            let (id, _) = crate::result_windows::enqueue_at(
                json!({"source":"保存","translated":"取消","source_code":"en","target_code":"zh","mode":"ocr_only","engine":"RapidOCR","pending":false,"ocr_pending":false}),
            )?;
            if !crate::result_windows::wait_for_presentation(&id, 0) {
                return Err("result not ready".into());
            }
            let result = app.get_webview_window(&id).ok_or("missing result")?;
            let position = result.outer_position().map_err(|e| e.to_string())?;
            let mut verified = vec![];
            for (language, html) in [
                ("en", "en"),
                ("zht", "zh-Hant"),
                ("ja", "ja"),
                ("zh", "zh-CN"),
            ] {
                replies.lock().unwrap().clear();
                crate::config::save(json!({"interface_language":language}))?;
                let expected_main = crate::localization::for_language("研译", language);
                let expected_result =
                    crate::localization::for_language("研译 · 截图识字", language);
                let deadline = std::time::Instant::now() + Duration::from_secs(5);
                loop {
                    for window in [&main, &result] {
                        let script = format!("window.__TAURI__.event.emit('paperbridge-i18n-probe',{{label:{},language:document.documentElement.lang,source:document.getElementById('input')?.value??document.getElementById('source-text')?.value,translation:document.getElementById('translated-text')?.value,save:document.getElementById('settings-save')?.textContent}})",json!(window.label()));
                        window.eval(&script).map_err(|e| e.to_string())?;
                    }
                    std::thread::sleep(Duration::from_millis(30));
                    let messages = replies.lock().unwrap();
                    let good = messages.get("main").is_some_and(|v| {
                        v["language"] == html
                            && v["source"] == "保存"
                            && v["save"] == crate::localization::for_language("保存设置", language)
                    }) && messages.get(&id).is_some_and(|v| {
                        v["language"] == html && v["source"] == "保存" && v["translation"] == "取消"
                    }) && main.title().ok().as_deref() == Some(expected_main.as_str())
                        && result.title().ok().as_deref() == Some(expected_result.as_str());
                    if good {
                        break;
                    }
                    if std::time::Instant::now() > deadline {
                        return Err(format!("live locale {language} failed: {messages:?}"));
                    }
                }
                if crate::config::read()?["interface_language"] != language
                    || result.outer_position().map_err(|e| e.to_string())? != position
                {
                    return Err("locale persistence or window position changed".into());
                }
                verified.push(language);
            }
            if crate::config::save(json!({"interface_language":"fr"})).is_ok() {
                return Err("accepted unsupported interface locale".into());
            }
            Ok(
                json!({"languages":verified,"native_titles":true,"live_webview_switch":true,"content_preserved":true,"geometry_preserved":true,"tray_present":app.tray_by_id("paperbridge-tray").is_some()}),
            )
        })();
        let ok = outcome.is_ok();
        let report = match outcome {
            Ok(value) => json!({"ok":true,"result":value}),
            Err(error) => json!({"ok":false,"error":error}),
        };
        let _ = crate::config::atomic(&path, &report);
        app.exit(if ok { 0 } else { 2 });
    });
}
/// Exercise the real main-page OCR dispatch with deliberately slow OCR.
pub fn start_ocr(app: tauri::AppHandle, path: std::path::PathBuf) {
    std::thread::spawn(move || {
        let outcome = (|| -> Result<Value, String> {
            let root = crate::root()?;
            std::thread::sleep(Duration::from_millis(500));
            let mut rounds = vec![];
            let mut first_id = String::new();
            for round in 1..=2 {
                crate::capture::dispatch(&app, "ocr")?;
                let deadline = std::time::Instant::now() + Duration::from_secs(5);
                let overlay = loop {
                    if let Some(w) = app
                        .webview_windows()
                        .into_values()
                        .find(|w| w.label().starts_with("capture-"))
                    {
                        break w;
                    }
                    if std::time::Instant::now() >= deadline {
                        return Err("截图选区未打开".into());
                    }
                    std::thread::sleep(Duration::from_millis(5));
                };
                let started = std::time::Instant::now();
                let task = tauri::async_runtime::spawn(crate::capture::submit_capture(
                    overlay,
                    100,
                    100,
                    240,
                    120,
                    "en".into(),
                    "zh".into(),
                ));
                let result = loop {
                    let result = app.webview_windows().into_values().find(|w| {
                        w.label().starts_with("result-") && w.is_visible().unwrap_or(false)
                    });
                    if let Some(w) = result {
                        if crate::result_windows::payload(w.label())
                            .ok()
                            .is_some_and(|p| p["ocr_pending"] == true)
                        {
                            break w;
                        }
                    }
                    if root.join(format!("data/ocr-request-{round}.json")).exists() {
                        return Err("小窗显示前 OCR 已开始".into());
                    }
                    if started.elapsed() > Duration::from_secs(4) {
                        return Err("识字小窗未及时打开".into());
                    }
                    std::thread::sleep(Duration::from_millis(5));
                };
                let visible_ms = started.elapsed().as_millis();
                let value = crate::result_windows::payload(result.label())?;
                if value["mode"] != "ocr_only" || !value["source"].as_str().unwrap_or("").is_empty()
                {
                    return Err("小窗未先显示识别等待状态".into());
                }
                if round == 1 {
                    first_id = result.label().into();
                } else if first_id != result.label() {
                    return Err("重复截图识字未复用窗口".into());
                }
                let original = result.outer_position().map_err(|e| e.to_string())?;
                let moved = tauri::PhysicalPosition::new(original.x + 30, original.y + 25);
                result.set_position(moved).map_err(|e| e.to_string())?;
                let deadline = std::time::Instant::now() + Duration::from_secs(8);
                while !root.join(format!("data/ocr-request-{round}.json")).exists() {
                    if std::time::Instant::now() >= deadline {
                        return Err("OCR 未启动".into());
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                if crate::result_windows::presented_revision(result.label())
                    != value["job_revision"].as_u64()
                {
                    return Err("识别等待界面绘制前 OCR 已开始".into());
                }
                if crate::result_windows::payload(result.label())?["ocr_pending"] != true {
                    return Err("延迟 OCR 未保持等待状态".into());
                }
                tauri::async_runtime::block_on(task).map_err(|e| e.to_string())??;
                let value = crate::result_windows::payload(result.label())?;
                if value["source"] != "Recognized page text"
                    || value["ocr_pending"] != false
                    || value["pending"] != false
                    || value["translated"] != ""
                {
                    return Err(format!("识字结果错误：{value}"));
                }
                if result.outer_position().map_err(|e| e.to_string())? != moved {
                    return Err("识字完成后窗口位置被重置".into());
                }
                rounds.push(json!({"visible_ms":visible_ms,"total_ms":started.elapsed().as_millis(),"painted_before_ocr":true,"source_only":true,"position_preserved":true}));
            }
            let window = app.get_webview_window(&first_id).ok_or("识字小窗已关闭")?;
            let before = crate::result_windows::payload(&first_id)?;
            let position = window.outer_position().map_err(|e| e.to_string())?;
            crate::result_inputs::retry_ocr(
                &first_id,
                &json!({"engine":"preset:probe-alternate","source":"en","target":"zh"}),
            )?;
            let deadline = std::time::Instant::now() + Duration::from_secs(8);
            loop {
                let value = crate::result_windows::payload(&first_id)?;
                if value["ocr_pending"] == false {
                    if value["source"] != "Alternate OCR text"
                        || value["engine"] != "preset:probe-alternate"
                        || value["ocr_image_token"] != before["ocr_image_token"]
                        || value["translated"] != ""
                    {
                        return Err(format!("切换 OCR 后结果无效：{value}"));
                    }
                    break;
                }
                if std::time::Instant::now() >= deadline {
                    return Err("切换引擎后未完成重新识别".into());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            if crate::config::read()?["ocr_engine"] != "preset:probe"
                || window.outer_position().map_err(|e| e.to_string())? != position
                || crate::capture::selecting()
            {
                return Err("切换 OCR 改变了全局设置、窗口位置或重新启动了截图".into());
            }
            if crate::result_inputs::retry_ocr(&first_id, &json!({"engine":"hymt"})).is_ok() {
                return Err("OCR 接受了文字翻译引擎".into());
            }
            Ok(
                json!({"rounds":rounds,"reused_window":true,"switch_ocr_on_same_image":true,"global_engine_preserved":true}),
            )
        })();
        let ok = outcome.is_ok();
        let report = match outcome {
            Ok(value) => json!({"ok":true,"result":value}),
            Err(error) => json!({"ok":false,"error":error}),
        };
        let _ = crate::config::atomic(&path, &report);
        app.exit(if ok { 0 } else { 2 });
    });
}
fn color_ratio(frame: &crate::capture::Frame, rgb: [u8; 3]) -> f64 {
    frame
        .pixels
        .chunks_exact(4)
        .filter(|p| (0..3).all(|i| (p[i] as i16 - rgb[i] as i16).abs() < 8))
        .count() as f64
        / (frame.width * frame.height) as f64
}
pub fn start(app: tauri::AppHandle, path: std::path::PathBuf) {
    std::thread::spawn(move || {
        let outcome = (|| -> Result<Value, String> {
            std::thread::sleep(Duration::from_millis(500));
            let main = app.get_webview_window("main").ok_or("没有主窗口")?;
            let pos = main.outer_position().map_err(|e| e.to_string())?;
            let make = |label: &str, query: &str| {
                WebviewWindowBuilder::new(
                    &app,
                    label,
                    WebviewUrl::App(format!("capture-probe.html?{query}").into()),
                )
                .title("研译 · 截图排除验证")
                .decorations(false)
                .shadow(false)
                .always_on_top(true)
                .inner_size(220.0, 150.0)
                .position(
                    pos.x as f64 / main.scale_factor().unwrap_or(1.0) + 70.0,
                    pos.y as f64 / main.scale_factor().unwrap_or(1.0) + 70.0,
                )
                .build()
                .map_err(|e| e.to_string())
            };
            let background = make("probe-background", "green")?;
            pause();
            let foreground = make("probe-foreground", "pink")?;
            let p = foreground.outer_position().map_err(|e| e.to_string())?;
            let size = foreground.inner_size().map_err(|e| e.to_string())?;
            let rect = Some((
                p.x + size.width as i32 / 2 - 20,
                p.y + size.height as i32 / 2 - 20,
                40,
                40,
            ));
            let mut ready = false;
            for _ in 0..40 {
                pause();
                if color_ratio(&crate::capture::grab(rect)?, [245, 25, 185]) > 0.95 {
                    ready = true;
                    break;
                }
            }
            if !ready {
                return Err("彩色窗口尚未显示".into());
            }
            let native_exclusion = if let Some(token) = crate::system::exclude_capture(&foreground)
            {
                crate::system::flush_capture();
                pause();
                let underlying = crate::capture::grab(rect)?;
                let good = color_ratio(&underlying, [20, 200, 80]) > 0.95;
                drop(token);
                pause();
                if !good {
                    return Err("排除窗口后没有捕获到底层内容".into());
                }
                Some(true)
            } else {
                None
            };
            if color_ratio(&crate::capture::grab(rect)?, [245, 25, 185]) < 0.95 {
                return Err("窗口排除标记没有恢复".into());
            }
            for w in app.webview_windows().into_values() {
                if w.is_visible().unwrap_or(false) {
                    w.hide().map_err(|e| e.to_string())?;
                }
            }
            crate::system::flush_capture();
            pause();
            let baseline = crate::capture::grab(rect)?;
            main.show().map_err(|e| e.to_string())?;
            background.show().map_err(|e| e.to_string())?;
            foreground.show().map_err(|e| e.to_string())?;
            pause();
            let clean = crate::capture_visibility::scene(&app, rect, true)?;
            let matched = baseline
                .pixels
                .chunks_exact(4)
                .zip(clean.pixels.chunks_exact(4))
                .filter(|(a, b)| (0..3).all(|i| (a[i] as i16 - b[i] as i16).abs() < 8))
                .count() as f64
                / (clean.width * clean.height) as f64;
            if matched < 0.9 {
                return Err(format!("截图与隐藏全部研译窗口的底图不一致：{matched}"));
            }
            if ![&main, &background, &foreground]
                .iter()
                .all(|w| w.is_visible().unwrap_or(false))
            {
                return Err("采样后有窗口未恢复".into());
            }
            crate::config::save(json!({"hide_on_quick_actions":false}))?;
            if crate::capture_visibility::hide_main(&app) {
                return Err("关闭设置后仍隐藏主窗口".into());
            }
            crate::config::save(json!({"hide_on_quick_actions":true}))?;
            if !crate::capture_visibility::hide_main(&app) {
                return Err("开启设置后未隐藏主窗口".into());
            }
            pause();
            if main.is_visible().unwrap_or(true) {
                return Err("主窗口仍可见".into());
            }
            crate::capture_visibility::restore_main(&app);
            pause();
            crate::capture::show(&app, "translate")?;
            let mut overlay = None;
            for _ in 0..80 {
                overlay = app
                    .webview_windows()
                    .into_values()
                    .find(|w| w.label().starts_with("capture-"));
                if overlay.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            crate::capture::cancel_capture(overlay.ok_or("没有截图选区")?)?;
            pause();
            if !main.is_visible().unwrap_or(false) {
                return Err("取消截图后主窗口未恢复".into());
            }
            let geometry = main.outer_position().map_err(|e| e.to_string())?;
            if geometry != pos {
                return Err("隐藏与恢复改变了主窗口位置".into());
            }
            let frame = crate::capture::Frame {
                x: rect.unwrap().0,
                y: rect.unwrap().1,
                width: 40,
                height: 40,
                pixels: [21, 71, 121, 255].repeat(40 * 40),
            };
            crate::dynamic::start(&app, frame, "en", "zh", None)?;
            let mut dynamic_window = None;
            for _ in 0..100 {
                dynamic_window = app
                    .webview_windows()
                    .into_values()
                    .find(|w| w.label().starts_with("result-"));
                if dynamic_window.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let dynamic_window = dynamic_window.ok_or("实时翻译小窗未打开")?;
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            loop {
                let value = crate::result_windows::payload(dynamic_window.label())?;
                let state = crate::dynamic::dynamic_state(dynamic_window.clone())?;
                if state["paused"] != true {
                    return Err("自动间隔翻译默认未关闭".into());
                }
                if value["translated"].as_str().is_some_and(|v| !v.is_empty())
                    && state["manual_busy"] == false
                    && state["manual_pending"] == false
                {
                    break;
                }
                if std::time::Instant::now() > deadline {
                    return Err("默认关闭自动间隔翻译时，首次截图未完成翻译".into());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let first_revision =
                crate::result_windows::payload(dynamic_window.label())?["job_revision"].clone();
            std::thread::sleep(Duration::from_millis(1200));
            if crate::result_windows::payload(dynamic_window.label())?["job_revision"]
                != first_revision
            {
                return Err("用户未开启时仍进行了自动间隔翻译".into());
            }
            for _ in 0..2 {
                let before = crate::result_windows::payload(dynamic_window.label())?
                    ["job_revision"]
                    .as_u64()
                    .unwrap_or(0);
                tauri::async_runtime::block_on(crate::dynamic::dynamic_control(
                    dynamic_window.clone(),
                    "refresh".into(),
                    None,
                ))?;
                let deadline = std::time::Instant::now() + Duration::from_secs(10);
                loop {
                    let result = crate::result_windows::payload(dynamic_window.label())?;
                    if result["job_revision"].as_u64().unwrap_or(0) > before
                        && result["translated"].as_str().is_some_and(|s| !s.is_empty())
                    {
                        break;
                    }
                    if std::time::Instant::now() > deadline {
                        return Err(format!("暂停时手动翻译没有完成：{result}"));
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                if crate::dynamic::dynamic_state(dynamic_window.clone())?["paused"] != true {
                    return Err("手动翻译改变了自动暂停状态".into());
                }
            }
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while crate::dynamic::dynamic_state(dynamic_window.clone())?["manual_busy"] == true {
                if std::time::Instant::now() > deadline {
                    return Err("手动翻译任务未结束".into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let before_enable = crate::result_windows::payload(dynamic_window.label())?
                ["job_revision"]
                .as_u64()
                .unwrap_or(0);
            let state = tauri::async_runtime::block_on(crate::dynamic::dynamic_control(
                dynamic_window.clone(),
                "resume".into(),
                None,
            ))?;
            if state["paused"] != false {
                return Err("无法开启自动间隔翻译".into());
            }
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            loop {
                let value = crate::result_windows::payload(dynamic_window.label())?;
                if value["job_revision"].as_u64().unwrap_or(0) > before_enable
                    && value["translated"].as_str().is_some_and(|v| !v.is_empty())
                {
                    break;
                }
                if std::time::Instant::now() > deadline {
                    return Err("开启自动间隔翻译后未再次翻译".into());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            tauri::async_runtime::block_on(crate::dynamic::dynamic_control(
                dynamic_window.clone(),
                "pause".into(),
                None,
            ))?;
            let stopped_revision =
                crate::result_windows::payload(dynamic_window.label())?["job_revision"].clone();
            std::thread::sleep(Duration::from_millis(1200));
            if crate::result_windows::payload(dynamic_window.label())?["job_revision"]
                != stopped_revision
            {
                return Err("关闭自动间隔翻译后仍更新了结果".into());
            }
            crate::config::save(json!({"result_open_behavior":"previous"}))?;
            tauri::async_runtime::block_on(crate::dynamic::dynamic_control(
                dynamic_window.clone(),
                "resume".into(),
                None,
            ))?;
            crate::dynamic::stop(&app);
            crate::dynamic::start(
                &app,
                crate::capture::Frame {
                    x: rect.unwrap().0,
                    y: rect.unwrap().1,
                    width: 40,
                    height: 40,
                    pixels: [21, 71, 121, 255].repeat(40 * 40),
                },
                "en",
                "zh",
                None,
            )?;
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(window) = app.webview_windows().into_values().find(|w| {
                    w.label().starts_with("result-") && w.label() != dynamic_window.label()
                }) {
                    if crate::dynamic::dynamic_state(window)?["paused"] != false {
                        return Err("重新打开实时翻译时未延续自动开关".into());
                    }
                    break;
                }
                if std::time::Instant::now() > deadline {
                    return Err("未重新打开实时小窗".into());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            crate::dynamic::stop(&app);
            crate::config::save(json!({"result_open_behavior":"defaults"}))?;
            if crate::result_options::opening(&crate::config::read()?, "dynamic")["dynamic_auto"]
                != false
            {
                return Err("默认设置未关闭自动间隔翻译".into());
            }
            Ok(
                json!({"native_exclusion":native_exclusion,"underlying_pixels":matched,"all_windows_restored":true,"setting_on_off":true,"cancel_restores_main":true,"geometry_preserved":true,"manual_refresh_while_paused":true,"manual_repeat_unchanged":true,"first_translation_with_auto_off":true,"auto_starts_only_when_enabled":true,"no_updates_after_disabled":true,"restore_last_closed_auto_state":true,"default_auto_stays_off":true}),
            )
        })();
        let ok = outcome.is_ok();
        let report = match outcome {
            Ok(value) => json!({"ok":true,"result":value}),
            Err(error) => json!({"ok":false,"error":error}),
        };
        let _ = crate::config::atomic(&path, &report);
        app.exit(if ok { 0 } else { 2 });
    });
}
