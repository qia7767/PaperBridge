//! User-initiated, frozen-screen color sampling without WebView2's native eyedropper.
use base64::Engine;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{mpsc, Arc, LazyLock, Mutex},
    time::Duration,
};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

struct Session {
    id: String,
    frames: HashMap<String, Arc<crate::capture::Frame>>,
    send: mpsc::Sender<Result<Option<String>, String>>,
    done: bool,
}
static ACTIVE: LazyLock<Mutex<Option<Session>>> = LazyLock::new(|| Mutex::new(None));
static RUNNING: Mutex<()> = Mutex::new(());

fn pixel(frame: &crate::capture::Frame, x: u32, y: u32) -> Result<String, String> {
    if x >= frame.width || y >= frame.height {
        return Err("取色位置超出屏幕范围".into());
    }
    let at = (y as usize * frame.width as usize + x as usize) * 4;
    let rgb = frame.pixels.get(at..at + 3).ok_or("屏幕像素数据无效")?;
    Ok(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]))
}

#[tauri::command]
pub async fn pick_screen_color(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Option<String>, String> {
    let owner = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = RUNNING
            .try_lock()
            .map_err(|_| "正在屏幕取色，请先完成或取消")?;
        // Snapshot before creating any overlays, so neither the magnifier nor the
        // overlay's UI can contaminate the sampled pixel.
        let monitors = xcap::Monitor::all().map_err(|e| e.to_string())?;
        let id = crate::id();
        let mut frames = HashMap::new();
        for (index, monitor) in monitors.into_iter().enumerate() {
            let image = monitor
                .capture_image()
                .map_err(|e| format!("屏幕取色失败：{e}"))?;
            let frame = crate::capture::Frame {
                x: monitor.x().map_err(|e| e.to_string())?,
                y: monitor.y().map_err(|e| e.to_string())?,
                width: image.width(),
                height: image.height(),
                pixels: image.into_raw(),
            };
            frames.insert(format!("color-pick-{id}-{index}"), Arc::new(frame));
        }
        if frames.is_empty() {
            return Err("未找到显示器".into());
        }
        let (send, receive) = mpsc::channel();
        let windows: Vec<_> = frames
            .iter()
            .map(|(label, f)| (label.clone(), f.x, f.y, f.width, f.height))
            .collect();
        let labels: Vec<_> = windows.iter().map(|v| v.0.clone()).collect();
        *ACTIVE.lock().map_err(|_| "屏幕取色暂时不可用")? = Some(Session {
            id: id.clone(),
            frames,
            send: send.clone(),
            done: false,
        });
        let handle = app.clone();
        let create = app.run_on_main_thread(move || {
            for (label, x, y, w, h) in windows {
                let result = WebviewWindowBuilder::new(
                    &handle,
                    &label,
                    WebviewUrl::App("color-pick.html".into()),
                )
                .title(crate::localization::text("研译 · 屏幕取色"))
                .decorations(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .visible(false)
                .data_directory(crate::root().unwrap_or_default().join("webview-data"))
                .build();
                match result {
                    Ok(win) => {
                        let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
                        let _ = win.set_size(tauri::PhysicalSize::new(w, h));
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                    Err(e) => {
                        let _ = send.send(Err(format!("无法打开屏幕取色：{e}")));
                        break;
                    }
                }
            }
        });
        let result = match create {
            Ok(()) => receive
                .recv_timeout(Duration::from_secs(120))
                .unwrap_or(Ok(None)),
            Err(e) => Err(e.to_string()),
        };
        if let Ok(mut active) = ACTIVE.lock() {
            if active.as_ref().is_some_and(|s| s.id == id) {
                active.take();
            }
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            for label in labels {
                if let Some(win) = handle.get_webview_window(&label) {
                    let _ = win.close();
                }
            }
            if let Some(win) = handle.get_webview_window(&owner) {
                let _ = win.set_focus();
            }
        });
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn color_pick_frame(window: tauri::WebviewWindow) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move||{
        let frame=ACTIVE.lock().map_err(|_|"屏幕取色暂时不可用")?.as_ref().and_then(|s|s.frames.get(window.label())).cloned().ok_or("屏幕取色已结束")?;
        Ok(json!({"width":frame.width,"height":frame.height,"image":format!("data:image/png;base64,{}",base64::engine::general_purpose::STANDARD.encode(frame.png()?))}))
    }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub fn color_pick_finish(
    window: tauri::WebviewWindow,
    x: Option<u32>,
    y: Option<u32>,
) -> Result<(), String> {
    let mut active = ACTIVE.lock().map_err(|_| "屏幕取色暂时不可用")?;
    let session = active.as_mut().ok_or("屏幕取色已结束")?;
    let frame = session.frames.get(window.label()).ok_or("屏幕取色已结束")?;
    let color = match (x, y) {
        (Some(x), Some(y)) => Some(pixel(frame, x, y)?),
        _ => None,
    };
    if !session.done {
        session.done = true;
        let _ = session.send.send(Ok(color));
    }
    Ok(())
}
pub fn forget(label: &str) {
    if let Ok(mut active) = ACTIVE.lock() {
        if let Some(session) = active.as_mut() {
            if !session.done && session.frames.contains_key(label) {
                session.done = true;
                let _ = session.send.send(Ok(None));
            }
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn samples_rgba_without_alpha_or_coordinate_scaling_errors() {
        let frame = crate::capture::Frame {
            x: -100,
            y: 50,
            width: 2,
            height: 2,
            pixels: vec![
                18, 52, 86, 255, 255, 0, 0, 255, 0, 255, 0, 100, 0, 0, 255, 0,
            ],
        };
        assert_eq!(super::pixel(&frame, 0, 0).unwrap(), "#123456");
        assert_eq!(super::pixel(&frame, 1, 1).unwrap(), "#0000ff");
        assert!(super::pixel(&frame, 2, 0).is_err());
    }
}
