//! Recover normal app windows after display/work-area/DPI changes. Capture overlays
//! deliberately keep their physical desktop coordinates and never enter this path.
use std::{
    collections::{HashMap, HashSet},
    sync::{LazyLock, Mutex},
};
use tauri::WebviewWindow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x: i64,
    y: i64,
    width: u32,
    height: u32,
}
impl Rect {
    fn right(self) -> i64 {
        self.x + i64::from(self.width)
    }
    fn bottom(self) -> i64 {
        self.y + i64::from(self.height)
    }
    fn intersect(self, other: Self) -> Option<Self> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (right, bottom) = (
            self.right().min(other.right()),
            self.bottom().min(other.bottom()),
        );
        (right > x && bottom > y).then(|| Self {
            x,
            y,
            width: (right - x) as u32,
            height: (bottom - y) as u32,
        })
    }
    fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
    fn distance(self, other: Self) -> i128 {
        let (x, y) = (
            self.x + i64::from(self.width) / 2,
            self.y + i64::from(self.height) / 2,
        );
        let (dx, dy) = (
            i128::from(x - x.clamp(other.x, other.right())),
            i128::from(y - y.clamp(other.y, other.bottom())),
        );
        dx * dx + dy * dy
    }
}
fn covered(rect: Rect, areas: &[Rect]) -> bool {
    let mut remaining = vec![rect];
    for area in areas {
        let mut next = Vec::new();
        for piece in remaining {
            let Some(hit) = piece.intersect(*area) else {
                next.push(piece);
                continue;
            };
            for (x, y, right, bottom) in [
                (piece.x, piece.y, piece.right(), hit.y),
                (piece.x, hit.bottom(), piece.right(), piece.bottom()),
                (piece.x, hit.y, hit.x, hit.bottom()),
                (hit.right(), hit.y, piece.right(), hit.bottom()),
            ] {
                if right > x && bottom > y {
                    next.push(Rect {
                        x,
                        y,
                        width: (right - x) as u32,
                        height: (bottom - y) as u32,
                    });
                }
            }
        }
        remaining = next;
        if remaining.is_empty() {
            return true;
        }
    }
    false
}
fn target(rect: Rect, areas: &[Rect]) -> Option<usize> {
    let overlap = areas
        .iter()
        .enumerate()
        .map(|(i, a)| (i, rect.intersect(*a).map_or(0, Rect::area)))
        .max_by_key(|v| v.1);
    if let Some((index, area)) = overlap {
        if area > 0 {
            return Some(index);
        }
    }
    areas
        .iter()
        .enumerate()
        .min_by_key(|(_, a)| rect.distance(**a))
        .map(|(i, _)| i)
}
fn fitted(rect: Rect, areas: &[Rect]) -> Option<Rect> {
    if covered(rect, areas) {
        return Some(rect);
    }
    let area = areas[target(rect, areas)?];
    let (width, height) = (rect.width.min(area.width), rect.height.min(area.height));
    Some(Rect {
        x: rect.x.clamp(area.x, area.right() - i64::from(width)),
        y: rect.y.clamp(area.y, area.bottom() - i64::from(height)),
        width,
        height,
    })
}
fn managed(label: &str) -> bool {
    matches!(
        label,
        "main" | "models" | "terms" | "history" | "documents" | "diagnostics"
    ) || label.starts_with("settings-")
        || label.starts_with("result-")
}
static MINIMUMS: LazyLock<Mutex<HashMap<String, (f64, f64)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static FITTING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
struct FitGuard(String);
impl Drop for FitGuard {
    fn drop(&mut self) {
        if let Ok(mut active) = FITTING.lock() {
            active.remove(&self.0);
        }
    }
}
fn desired_minimum(window: &WebviewWindow) -> (f64, f64) {
    if let Some(value) = MINIMUMS
        .lock()
        .ok()
        .and_then(|m| m.get(window.label()).copied())
    {
        return value;
    }
    match window.label() {
        "main" => (700., 430.),
        "models" => (620., 440.),
        "terms" => (680., 440.),
        "history" => (640., 420.),
        "documents" => (700., 450.),
        "diagnostics" => (560., 380.),
        label if label.starts_with("settings-") => (680., 440.),
        _ => (
            200.,
            if crate::result_options::current(window.label())["immersive"] == true {
                120.
            } else {
                220.
            },
        ),
    }
}
fn bounded_minimum(
    desired: (f64, f64),
    available: (u32, u32),
    frame: (u32, u32),
    scale: f64,
) -> (f64, f64) {
    (
        desired
            .0
            .min(f64::from(available.0.saturating_sub(frame.0).max(1)) / scale),
        desired
            .1
            .min(f64::from(available.1.saturating_sub(frame.1).max(1)) / scale),
    )
}
pub fn set_minimum(window: &WebviewWindow, width: f64, height: f64) -> Result<(f64, f64), String> {
    if let Ok(mut m) = MINIMUMS.lock() {
        m.insert(window.label().into(), (width, height));
    }
    let minimum = if let (Ok(Some(m)), Ok(outer), Ok(inner)) = (
        window.current_monitor(),
        window.outer_size(),
        window.inner_size(),
    ) {
        let size = m.work_area().size;
        bounded_minimum(
            (width, height),
            (size.width, size.height),
            (
                outer.width.saturating_sub(inner.width),
                outer.height.saturating_sub(inner.height),
            ),
            m.scale_factor(),
        )
    } else {
        (width, height)
    };
    window
        .set_min_size(Some(tauri::LogicalSize::new(minimum.0, minimum.1)))
        .map_err(|e| e.to_string())?;
    Ok(minimum)
}
pub fn ensure_visible(window: &WebviewWindow) -> Result<(), String> {
    if !managed(window.label())
        || window.is_minimized().unwrap_or(false)
        || window.is_maximized().unwrap_or(false)
    {
        return Ok(());
    }
    if !FITTING
        .lock()
        .map_err(|_| "窗口位置锁定")?
        .insert(window.label().into())
    {
        return Ok(());
    }
    let _guard = FitGuard(window.label().into());
    let monitors = window.available_monitors().map_err(|e| e.to_string())?;
    let areas: Vec<_> = monitors
        .iter()
        .map(|m| {
            let a = m.work_area();
            Rect {
                x: i64::from(a.position.x),
                y: i64::from(a.position.y),
                width: a.size.width,
                height: a.size.height,
            }
        })
        .collect();
    if areas.is_empty() || areas.iter().any(|a| a.width == 0 || a.height == 0) {
        return Ok(());
    }
    for _ in 0..2 {
        let pos = window.outer_position().map_err(|e| e.to_string())?;
        let size = window.outer_size().map_err(|e| e.to_string())?;
        let rect = Rect {
            x: i64::from(pos.x),
            y: i64::from(pos.y),
            width: size.width,
            height: size.height,
        };
        let Some(index) = target(rect, &areas) else {
            return Ok(());
        };
        let area = areas[index];
        let inner = window.inner_size().map_err(|e| e.to_string())?;
        let frame = (
            size.width.saturating_sub(inner.width),
            size.height.saturating_sub(inner.height),
        );
        let minimum = bounded_minimum(
            desired_minimum(window),
            (area.width, area.height),
            frame,
            monitors[index].scale_factor(),
        );
        window
            .set_min_size(Some(tauri::LogicalSize::new(minimum.0, minimum.1)))
            .map_err(|e| e.to_string())?;
        if window
            .outer_size()
            .ok()
            .is_some_and(|current| current != size)
        {
            continue;
        }
        let Some(fit) = fitted(rect, &areas) else {
            return Ok(());
        };
        if fit == rect {
            return Ok(());
        }
        window
            .set_position(tauri::PhysicalPosition::new(fit.x as i32, fit.y as i32))
            .map_err(|e| e.to_string())?;
        if fit.width != size.width || fit.height != size.height {
            window
                .set_size(tauri::PhysicalSize::new(
                    fit.width.saturating_sub(frame.0).max(1),
                    fit.height.saturating_sub(frame.1).max(1),
                ))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
pub fn forget(label: &str) {
    if let Ok(mut m) = MINIMUMS.lock() {
        m.remove(label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(x: i64, y: i64, width: u32, height: u32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }
    #[test]
    fn removed_monitor_and_partly_hidden_windows_are_recovered() {
        let screen = rect(0, 0, 1920, 1040);
        assert_eq!(
            fitted(rect(2600, 100, 640, 360), &[screen]),
            Some(rect(1280, 100, 640, 360))
        );
        assert_eq!(
            fitted(rect(1800, 900, 640, 360), &[screen]),
            Some(rect(1280, 680, 640, 360))
        );
        assert_eq!(
            fitted(rect(-1200, -500, 640, 360), &[screen]),
            Some(rect(0, 0, 640, 360))
        );
    }
    #[test]
    fn negative_coordinates_and_fully_visible_spanning_windows_are_kept() {
        let screens = [rect(-1920, 0, 1920, 1040), rect(0, 0, 1920, 1040)];
        for window in [rect(-1700, 80, 640, 360), rect(-320, 100, 640, 360)] {
            assert_eq!(fitted(window, &screens), Some(window));
        }
    }
    #[test]
    fn taskbars_holes_and_oversized_windows_are_accounted_for() {
        let screen = rect(40, 30, 1240, 650);
        assert_eq!(fitted(rect(0, 0, 2000, 1200), &[screen]), Some(screen));
        let screens = [rect(0, 0, 1920, 1080), rect(1920, 200, 1920, 1080)];
        let fit = fitted(rect(1800, 50, 640, 400), &screens).unwrap();
        assert!(covered(fit, &screens));
        assert_eq!(fit.y, 200);
        assert!(!covered(rect(1800, 50, 640, 400), &screens));
    }
    #[test]
    fn duplicate_monitors_do_not_hide_offscreen_parts() {
        let area = rect(0, 0, 1920, 1040);
        assert!(!covered(rect(1800, 0, 640, 360), &[area, area]));
        assert_eq!(
            fitted(rect(1800, 0, 640, 360), &[area, area]),
            Some(rect(1280, 0, 640, 360))
        );
        assert_eq!(fitted(rect(0, 0, 640, 360), &[]), None);
    }
    #[test]
    fn minimum_sizes_fit_small_high_dpi_work_areas() {
        assert_eq!(
            bounded_minimum((700., 430.), (800, 560), (16, 40), 2.),
            (392., 260.)
        );
        assert_eq!(
            bounded_minimum((200., 120.), (1920, 1040), (0, 0), 1.5),
            (200., 120.)
        );
        assert!(!managed("region-test"));
        assert!(!managed("capture"));
        assert!(!managed("color-picker"));
        assert!(managed("result-test"));
        assert!(managed("settings-providers"));
    }
}
