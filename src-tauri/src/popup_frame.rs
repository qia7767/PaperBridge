//! The web page owns the visible popup outline. DWM still owns the shadow and
//! Tao keeps its native resize hit testing; neither needs a painted DWM border.
use tauri::WebviewWindow;

#[cfg(windows)]
fn apply_native(raw: isize) {
    use windows::Win32::{
        Foundation::HWND,
        Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
            DWMWCP_DONOTROUND, DWM_WINDOW_CORNER_PREFERENCE,
        },
    };
    let hwnd = HWND(raw as *mut _);
    // DWMWA_COLOR_NONE suppresses DWM's one-pixel outline on Windows 11.
    // Older Windows versions reject these attributes; keep their resize/shadow
    // support rather than removing WS_THICKFRAME or disabling NC rendering.
    let border: u32 = 0xfffffffe;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border as *const u32).cast(),
            std::mem::size_of_val(&border) as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&DWMWCP_DONOTROUND as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of_val(&DWMWCP_DONOTROUND) as u32,
        );
    }
}

pub fn prepare(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    apply_native(window.hwnd().map_err(|e| e.to_string())?.0 as isize);
    #[cfg(not(windows))]
    let _ = window;
    Ok(())
}

pub fn set_shadow(window: &WebviewWindow, enabled: bool) -> Result<(), String> {
    window.set_shadow(enabled).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        let raw = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
        // Both operations use Wry's UI queue. Reapply AFTER SetShadow, which can
        // restore the native non-client appearance of an undecorated window.
        window
            .with_webview(move |_| apply_native(raw))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows::{
        core::w,
        Win32::{
            Graphics::Dwm::{
                DwmGetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
            },
            UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GetWindowLongPtrW, GWL_STYLE, WINDOW_EX_STYLE,
                WS_POPUP, WS_THICKFRAME,
            },
        },
    };

    #[test]
    fn dwm_outline_is_disabled_without_removing_native_resize_style() {
        unsafe {
            // Hidden native window only: no WebView, desktop capture or models.
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("PaperBridge frame test"),
                WS_POPUP | WS_THICKFRAME,
                0,
                0,
                200,
                100,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            apply_native(hwnd.0 as isize);
            let mut border = 0u32;
            let supported = DwmGetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&mut border as *mut u32).cast(),
                4,
            )
            .is_ok();
            let mut corner = 0u32;
            let corner_supported = DwmGetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&mut corner as *mut u32).cast(),
                4,
            )
            .is_ok();
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            DestroyWindow(hwnd).unwrap();
            if supported {
                assert_eq!(border, 0xfffffffe);
            }
            if corner_supported {
                assert_eq!(corner, 1);
            }
            assert_ne!(style & WS_THICKFRAME.0, 0);
        }
    }
}
