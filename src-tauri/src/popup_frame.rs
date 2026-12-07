//! The page owns the popup outline, rounded corners and shadow.
//! Transparent page-edge handles start native resizing without an overlapping HWND.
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
    // Older Windows versions reject these optional attributes. Native shadow
    // is disabled separately; the transparent page paints the complete surface.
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

#[cfg(windows)]
fn install(raw: isize) -> Result<(), String> {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            FindWindowExW, SetWindowPos, ShowWindow, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, SWP_NOZORDER, SW_HIDE,
        },
    };
    let hwnd = HWND(raw as *mut _);
    unsafe {
        apply_native(raw);
        // Tauri's unpainted sibling HWND still clips WebView pixels along its
        // resize region (all sides without shadows, the top with shadows).
        // Keep the HWND alive for Tauri's resize/shadow handlers, but hide it.
        // Page-edge handles invoke the same native resize operation instead.
        if let Ok(overlay) = FindWindowExW(
            Some(hwnd),
            None,
            windows::core::w!("TAURI_DRAG_RESIZE_BORDERS"),
            windows::core::w!("TAURI_DRAG_RESIZE_WINDOW"),
        ) {
            let _ = ShowWindow(overlay, SW_HIDE);
        }
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn prepare(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    {
        window.set_shadow(false).map_err(|e| e.to_string())?;
        refresh(window)?;
    }
    #[cfg(not(windows))]
    let _ = window;
    Ok(())
}

pub fn set_shadow(window: &WebviewWindow, _enabled: bool) -> Result<(), String> {
    // Keep the IPC compatible with saved styles. The checkbox now controls the
    // CSS shadow; native undecorated shadows add their own one-pixel frame.
    window.set_shadow(false).map_err(|e| e.to_string())?;
    refresh(window)
}
pub fn refresh(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    {
        let raw = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
        // Apply after SetShadow/SetTheme on Wry's UI queue.
        window
            .with_webview(move |_| {
                let _ = install(raw);
            })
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
            install(hwnd.0 as isize).unwrap();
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
    #[test]
    fn resize_overlay_stays_hidden_without_removing_native_resize_style() {
        use windows::Win32::UI::WindowsAndMessaging::{
            DefWindowProcW, RegisterClassW, ShowWindow, UnregisterClassW, SW_SHOWNOACTIVATE,
            WNDCLASSW, WS_CHILD, WS_VISIBLE,
        };
        unsafe extern "system" fn default_proc(
            hwnd: windows::Win32::Foundation::HWND,
            message: u32,
            wparam: windows::Win32::Foundation::WPARAM,
            lparam: windows::Win32::Foundation::LPARAM,
        ) -> windows::Win32::Foundation::LRESULT {
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        unsafe {
            let class = w!("TAURI_DRAG_RESIZE_BORDERS");
            assert_ne!(
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(default_proc),
                    lpszClassName: class,
                    ..Default::default()
                }),
                0
            );
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("Resize overlay test"),
                WS_POPUP | WS_THICKFRAME,
                0,
                0,
                300,
                180,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let child = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                w!("TAURI_DRAG_RESIZE_WINDOW"),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                300,
                180,
                Some(parent),
                None,
                None,
                None,
            )
            .unwrap();
            for _ in 0..2 {
                let _ = ShowWindow(child, SW_SHOWNOACTIVATE);
                assert_ne!(GetWindowLongPtrW(child, GWL_STYLE) as u32 & WS_VISIBLE.0, 0);
                install(parent.0 as isize).unwrap();
                assert_eq!(GetWindowLongPtrW(child, GWL_STYLE) as u32 & WS_VISIBLE.0, 0);
                assert_ne!(
                    GetWindowLongPtrW(parent, GWL_STYLE) as u32 & WS_THICKFRAME.0,
                    0
                );
            }
            DestroyWindow(parent).unwrap();
            UnregisterClassW(class, None).unwrap();
        }
    }
}
