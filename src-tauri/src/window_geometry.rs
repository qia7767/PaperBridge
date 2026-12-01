use serde_json::json;
use tauri::Manager;
#[derive(Clone, Copy)]
struct DragGeometry {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
}
static DRAGS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, DragGeometry>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
#[tauri::command]
pub async fn drag_window(
    window: tauri::WebviewWindow,
    dx: f64,
    dy: f64,
    edge: String,
    start: bool,
    end: bool,
) -> Result<(), String> {
    let label = window.label();
    if !(label.starts_with("result-") || label.starts_with("region-"))
        || !["move", "n", "s", "e", "w", "nw", "ne", "sw", "se"].contains(&edge.as_str())
        || !dx.is_finite()
        || !dy.is_finite()
        || dx.abs() > 100000.0
        || dy.abs() > 100000.0
    {
        return Err("窗口拖动参数无效".into());
    }
    let initial = if start {
        let p = window.outer_position().map_err(|e| e.to_string())?;
        let z = window.outer_size().map_err(|e| e.to_string())?;
        Some(DragGeometry {
            x: p.x,
            y: p.y,
            width: z.width,
            height: z.height,
            scale: window.scale_factor().unwrap_or(1.0),
        })
    } else {
        None
    };
    let origin = {
        let mut drags = DRAGS.lock().map_err(|_| "窗口拖动锁定")?;
        if let Some(initial) = initial {
            drags.insert(label.into(), initial);
        }
        let origin = *drags.get(label).ok_or("拖动已结束")?;
        if end {
            drags.remove(label);
        }
        origin
    };
    let delta_x = (dx * origin.scale).round() as i32;
    let delta_y = (dy * origin.scale).round() as i32;
    if let Some(path) = std::env::var_os("PAPERBRIDGE_GEOMETRY_TRACE") {
        use enigo::Mouse;
        let cursor = enigo::Enigo::new(&enigo::Settings::default())
            .ok()
            .and_then(|e| e.location().ok());
        let _=std::fs::write(path,json!({"dx":dx,"dy":dy,"scale":origin.scale,"window_x":origin.x,"window_y":origin.y,"cursor":cursor,"start":start,"end":end}).to_string());
    }
    let (mut x, mut y, mut width, mut height) = (
        origin.x,
        origin.y,
        origin.width as i32,
        origin.height as i32,
    );
    if edge == "move" {
        x += delta_x;
        y += delta_y;
    } else {
        let minimum = (32.0 * origin.scale).ceil() as i32;
        if edge.contains('e') {
            width = (width + delta_x).max(minimum);
        }
        if edge.contains('s') {
            height = (height + delta_y).max(minimum);
        }
        if edge.contains('w') {
            let shift = delta_x.min(width - minimum);
            x += shift;
            width -= shift;
        }
        if edge.contains('n') {
            let shift = delta_y.min(height - minimum);
            y += shift;
            height -= shift;
        }
        window
            .set_size(tauri::PhysicalSize::new(width as u32, height as u32))
            .map_err(|e| e.to_string())?;
    }
    window
        .set_position(tauri::PhysicalPosition::new(x, y))
        .map_err(|e| e.to_string())
}
pub fn dragging() -> bool {
    DRAGS.lock().ok().is_some_and(|drags| !drags.is_empty())
}
pub fn forget(label: &str) {
    if let Ok(mut drags) = DRAGS.lock() {
        drags.remove(label);
    }
}
fn path() -> Result<std::path::PathBuf, String> {
    Ok(crate::root()?.join("data/window-main.json"))
}
pub fn restore(window: &tauri::WebviewWindow) {
    if !crate::config::read()
        .ok()
        .is_some_and(|v| v["remember_main_geometry"].as_bool() == Some(true))
    {
        return;
    }
    let Some(v) = path()
        .ok()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
    else {
        return;
    };
    let w = v["width"].as_f64().unwrap_or(880.0).clamp(700.0, 2400.0);
    let h = v["height"].as_f64().unwrap_or(440.0).clamp(430.0, 1800.0);
    let _ = window.set_size(tauri::LogicalSize::new(w, h));
    let x = v["x"].as_i64().unwrap_or(0) as i32;
    let y = v["y"].as_i64().unwrap_or(0) as i32;
    if v["x"].is_number()
        && v["y"].is_number()
        && window.available_monitors().ok().is_some_and(|monitors| {
            monitors.iter().any(|m| {
                let p = m.position();
                let s = m.size();
                x >= p.x
                    && y >= p.y
                    && x + 100 < p.x + s.width as i32
                    && y + 80 < p.y + s.height as i32
            })
        })
    {
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    } else {
        let _ = window.center();
    }
    if v["maximized"] == true {
        let _ = window.maximize();
    }
}
pub fn save(window: &tauri::Window) {
    if window.label() != "main"
        || !crate::config::read()
            .ok()
            .is_some_and(|v| v["remember_main_geometry"] == true)
    {
        return;
    }
    if window.is_minimized().unwrap_or(true) {
        return;
    }
    if window.is_maximized().unwrap_or(false) {
        if let Ok(path) = path() {
            let mut value = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .unwrap_or(json!({}));
            value["maximized"] = json!(true);
            let _ = crate::config::atomic(&path, &value);
        }
        return;
    }
    if let (Ok(s), Ok(p), Ok(scale), Ok(path)) = (
        window.inner_size(),
        window.outer_position(),
        window.scale_factor(),
        path(),
    ) {
        let _ = crate::config::atomic(
            &path,
            &json!({"width":s.width as f64/scale,"height":s.height as f64/scale,"x":p.x,"y":p.y,"maximized":false}),
        );
    }
}
#[tauri::command]
pub async fn reset_window_geometry(app: tauri::AppHandle, kind: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || reset_geometry(app, kind))
        .await
        .map_err(|e| e.to_string())?
}
fn reset_geometry(app: tauri::AppHandle, kind: String) -> Result<(), String> {
    let files = match kind.as_str() {
        "main" => vec!["main"],
        "result" => vec![
            "translation",
            "text",
            "ocr",
            "ocr_only",
            "dynamic",
            "selection",
        ],
        "positions" => vec![
            "main",
            "translation",
            "text",
            "ocr",
            "ocr_only",
            "dynamic",
            "selection",
        ],
        _ => return Err("无效窗口类型".into()),
    };
    for name in files {
        let p = crate::root()?.join(format!("data/window-{name}.json"));
        if p.exists() {
            if kind == "positions" {
                let mut v: serde_json::Value =
                    serde_json::from_slice(&std::fs::read(&p).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())?;
                v["x"] = json!(null);
                v["y"] = json!(null);
                v["maximized"] = json!(false);
                crate::config::atomic(&p, &v)?;
            } else {
                std::fs::remove_file(p).map_err(|e| e.to_string())?;
            }
        }
    }
    for (label, w) in app.webview_windows() {
        if kind == "positions" && (label == "main" || label.starts_with("result-")) {
            w.center().map_err(|e| e.to_string())?;
            continue;
        }
        if kind == "main" && label == "main" {
            let _ = w.unmaximize();
            w.set_size(tauri::LogicalSize::new(880.0, 440.0))
                .map_err(|e| e.to_string())?;
            w.center().map_err(|e| e.to_string())?;
        } else if kind == "result" && label.starts_with("result-") {
            let _ = w.unmaximize();
            w.set_size(tauri::LogicalSize::new(640.0, 360.0))
                .map_err(|e| e.to_string())?;
            w.center().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// Coalesce resize/move storms; disk persistence never runs on every desktop event.
static SAVE_PENDING: std::sync::Mutex<Option<(tauri::Window, std::time::Instant)>> =
    std::sync::Mutex::new(None);
static SAVE_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn schedule_save(window: &tauri::Window) {
    if window.label() != "main" {
        return;
    }
    if let Ok(mut pending) = SAVE_PENDING.lock() {
        *pending = Some((window.clone(), std::time::Instant::now()));
        if SAVE_RUNNING.swap(true, std::sync::atomic::Ordering::AcqRel) {
            return;
        }
    } else {
        return;
    }
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(160));
        let window = {
            let mut pending = SAVE_PENDING.lock().unwrap();
            if pending
                .as_ref()
                .is_some_and(|(_, at)| at.elapsed() < std::time::Duration::from_millis(150))
            {
                continue;
            }
            match pending.take() {
                Some((window, _)) => window,
                None => {
                    SAVE_RUNNING.store(false, std::sync::atomic::Ordering::Release);
                    break;
                }
            }
        };
        save(&window);
    });
}
