//! The page owns the popup outline; DWM provides only the shadow.
//! Transparent page-edge handles start native resizing without an overlapping HWND.
use tauri::WebviewWindow;

#[cfg(windows)]
const SUBCLASS_ID: usize = 0x5042_4652;

#[cfg(windows)]
unsafe extern "system" fn frame_proc(
    hwnd: windows::Win32::Foundation::HWND,
    message: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    _: usize,
    _: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::{
        Foundation::RECT,
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass},
            WindowsAndMessaging::{IsZoomed, NCCALCSIZE_PARAMS, WM_NCCALCSIZE, WM_NCDESTROY},
        },
    };
    if message == WM_NCCALCSIZE && lparam.0 != 0 {
        let rect = if wparam.0 == 0 {
            lparam.0 as *mut RECT
        } else {
            &mut (*(lparam.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0] as *mut RECT
        };
        let bounds = *rect;
        // Keep Tao's maximized/taskbar handling, but give the whole normal
        // window to the transparent webview. Retained NC insets leave a square
        // frame outside the page's rounded corners, including a white top row.
        let result = DefSubclassProc(hwnd, message, wparam, lparam);
        if !IsZoomed(hwnd).as_bool() {
            *rect = bounds;
            return windows::Win32::Foundation::LRESULT(0);
        }
        return result;
    }
    if message == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(frame_proc), SUBCLASS_ID);
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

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

#[cfg(windows)]
fn install(raw: isize) -> Result<(), String> {
    use windows::Win32::{
        Foundation::HWND,
        UI::{
            Shell::SetWindowSubclass,
            WindowsAndMessaging::{
                FindWindowExW, SetWindowPos, ShowWindow, SWP_FRAMECHANGED, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE,
            },
        },
    };
    let hwnd = HWND(raw as *mut _);
    unsafe {
        if !SetWindowSubclass(hwnd, Some(frame_proc), SUBCLASS_ID, 0).as_bool() {
            return Err("无法初始化小窗边框".into());
        }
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
        let size = window.inner_size().map_err(|e| e.to_string())?;
        install(window.hwnd().map_err(|e| e.to_string())?.0 as isize)?;
        // Tao's constructor added its original insets. Subsequent sizing uses
        // the measured outer/client difference (now zero), so restore the
        // requested client size once, before geometry restoration and reveal.
        window.set_size(size).map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    let _ = window;
    Ok(())
}

pub fn set_shadow(window: &WebviewWindow, enabled: bool) -> Result<(), String> {
    window.set_shadow(enabled).map_err(|e| e.to_string())?;
    refresh(window)
}
pub fn refresh(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    {
        let raw = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
        // Both operations use Wry's UI queue. Reapply AFTER SetShadow, which can
        // restore the native non-client appearance of an undecorated window.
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
            let mut outer = windows::Win32::Foundation::RECT::default();
            let mut client = windows::Win32::Foundation::RECT::default();
            windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut outer).unwrap();
            windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client).unwrap();
            assert_eq!(
                (client.right, client.bottom),
                (outer.right - outer.left, outer.bottom - outer.top)
            );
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
    unsafe extern "system" fn retained_insets(
        hwnd: windows::Win32::Foundation::HWND,
        message: u32,
        wparam: windows::Win32::Foundation::WPARAM,
        lparam: windows::Win32::Foundation::LPARAM,
        _: usize,
        inset: usize,
    ) -> windows::Win32::Foundation::LRESULT {
        use windows::Win32::{
            Foundation::{LRESULT, RECT},
            UI::{
                Shell::DefSubclassProc,
                WindowsAndMessaging::{NCCALCSIZE_PARAMS, WM_NCCALCSIZE},
            },
        };
        if message == WM_NCCALCSIZE {
            let rect = if wparam.0 == 0 {
                lparam.0 as *mut RECT
            } else {
                &mut (*(lparam.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0] as *mut RECT
            };
            (*rect).left += 8;
            (*rect).right -= 8;
            (*rect).top += inset as i32;
            (*rect).bottom -= 8;
            return LRESULT(0);
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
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
    #[test]
    fn all_four_insets_stay_removed_after_shadow_and_dpi_changes() {
        use windows::Win32::{
            Foundation::{LPARAM, RECT, WPARAM},
            UI::{
                Shell::SetWindowSubclass,
                WindowsAndMessaging::{SendMessageW, NCCALCSIZE_PARAMS, WM_NCCALCSIZE},
            },
        };
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("Frame insets test"),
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
            assert!(SetWindowSubclass(hwnd, Some(retained_insets), 2, 1).as_bool());
            install(hwnd.0 as isize).unwrap();
            for inset in [1, 0, 2, 1] {
                assert!(SetWindowSubclass(hwnd, Some(retained_insets), 2, inset).as_bool());
                install(hwnd.0 as isize).unwrap();
                let bounds = RECT {
                    left: 20,
                    top: 30,
                    right: 400,
                    bottom: 300,
                };
                let mut rect = bounds;
                SendMessageW(
                    hwnd,
                    WM_NCCALCSIZE,
                    Some(WPARAM(0)),
                    Some(LPARAM((&mut rect as *mut RECT) as isize)),
                );
                assert_eq!(rect, bounds);
                let mut params = NCCALCSIZE_PARAMS::default();
                params.rgrc[0] = bounds;
                SendMessageW(
                    hwnd,
                    WM_NCCALCSIZE,
                    Some(WPARAM(1)),
                    Some(LPARAM((&mut params as *mut NCCALCSIZE_PARAMS) as isize)),
                );
                assert_eq!(params.rgrc[0], bounds);
            }
            DestroyWindow(hwnd).unwrap();
        }
    }
}
