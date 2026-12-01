use std::{sync::Mutex, time::Duration};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Security::Credentials::*,
        System::{DataExchange::*, JobObjects::*, Memory::*},
        UI::WindowsAndMessaging::*,
    },
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn wait_for_modifiers_released() -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };
    let deadline = std::time::Instant::now() + Duration::from_millis(1500);
    while [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
        .iter()
        .any(|key| unsafe { GetAsyncKeyState(key.0 as i32) } < 0)
    {
        if std::time::Instant::now() >= deadline {
            return Err("请松开快捷键后再试".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}
static JOB: Mutex<usize> = Mutex::new(0);
#[repr(C)]
struct OsVersion {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    service_pack: [u16; 128],
}
#[link(name = "ntdll")]
extern "system" {
    fn RtlGetVersion(version: *mut OsVersion) -> i32;
}
fn has_capture_exclusion(major: u32, build: u32) -> bool {
    major > 10 || (major == 10 && build >= 19041)
}
fn supported_exclusion() -> bool {
    static SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SUPPORTED.get_or_init(|| {
        let mut v = OsVersion {
            size: std::mem::size_of::<OsVersion>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            service_pack: [0; 128],
        };
        unsafe { RtlGetVersion(&mut v) == 0 && has_capture_exclusion(v.major, v.build) }
    })
}
pub struct CaptureExclusion {
    window: HWND,
    previous: WINDOW_DISPLAY_AFFINITY,
}
impl Drop for CaptureExclusion {
    fn drop(&mut self) {
        let _ = unsafe { SetWindowDisplayAffinity(self.window, self.previous) };
    }
}
pub fn exclude_capture(raw: isize) -> Option<CaptureExclusion> {
    if !supported_exclusion() {
        return None;
    }
    let window = HWND(raw as _);
    let mut previous = 0;
    unsafe {
        GetWindowDisplayAffinity(window, &mut previous).ok()?;
        SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE).ok()?;
    }
    let guard = CaptureExclusion {
        window,
        previous: WINDOW_DISPLAY_AFFINITY(previous),
    };
    let mut actual = 0;
    if unsafe { GetWindowDisplayAffinity(window, &mut actual) }.is_err()
        || actual != WDA_EXCLUDEFROMCAPTURE.0
    {
        return None;
    }
    Some(guard)
}
pub fn flush_capture() {
    let _ = unsafe { windows::Win32::Graphics::Dwm::DwmFlush() };
}
#[cfg(test)]
mod capture_tests {
    use super::*;
    #[test]
    fn older_windows_fall_back_to_hiding_instead_of_black_rectangles() {
        assert!(!has_capture_exclusion(6, 9600));
        assert!(!has_capture_exclusion(10, 18363));
        assert!(has_capture_exclusion(10, 19041));
        assert!(has_capture_exclusion(10, 26100));
    }
}
pub fn stop_children() {
    if let Ok(job) = JOB.lock() {
        if *job != 0 {
            let _ = unsafe { TerminateJobObject(HANDLE(*job as _), 0) };
        }
    }
}
pub fn assign_job(process: std::os::windows::io::RawHandle) -> Result<(), String> {
    unsafe {
        let mut job = JOB.lock().map_err(|_| "进程管理锁定")?;
        if *job == 0 {
            let h = CreateJobObjectW(None, None).map_err(|e| e.to_string())?;
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as _,
                std::mem::size_of_val(&limits) as u32,
            )
            .map_err(|e| e.to_string())?;
            *job = h.0 as usize;
        }
        AssignProcessToJobObject(HANDLE(*job as _), HANDLE(process)).map_err(|e| e.to_string())
    }
}
pub fn credential_read(target: &str) -> Option<(String, String)> {
    unsafe {
        let target = wide(target);
        let mut value = std::ptr::null_mut();
        CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut value).ok()?;
        if value.is_null() {
            return None;
        }
        let c = &*value;
        let username = c.UserName.to_string().unwrap_or_default();
        let raw = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
        let words: Vec<u16> = raw
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let secret =
            String::from_utf16(&words).unwrap_or_else(|_| String::from_utf8_lossy(raw).to_string());
        CredFree(value as _);
        Some((username, secret))
    }
}
thread_local! {static CLIP_OWNER:std::cell::Cell<isize>=const{std::cell::Cell::new(0)};}
fn clip_owner() -> Result<HWND, String> {
    CLIP_OWNER.with(|owner| {
        if owner.get() != 0 {
            return Ok(HWND(owner.get() as _));
        }
        let h = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("PaperBridge clipboard"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }
        .map_err(|e| e.to_string())?;
        owner.set(h.0 as isize);
        Ok(h)
    })
}
fn open_clip() -> Result<(), String> {
    let owner = clip_owner()?;
    for _ in 0..20 {
        if unsafe { OpenClipboard(Some(owner)) }.is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(15))
    }
    Err("剪贴板正在被其他程序使用，请重试".into())
}
unsafe fn put_format(format: u32, bytes: &[u8]) -> Result<(), String> {
    let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|e| e.to_string())?;
    let ptr = GlobalLock(mem);
    if ptr.is_null() {
        return Err("剪贴板内存分配失败".into());
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len());
    let _ = GlobalUnlock(mem);
    SetClipboardData(format, Some(HANDLE(mem.0))).map_err(|e| e.to_string())?;
    Ok(())
}
pub struct ClipboardSnapshot {
    formats: Vec<(u32, Vec<u8>)>,
}
pub fn snapshot_clipboard() -> Result<ClipboardSnapshot, String> {
    open_clip()?;
    let mut formats = Vec::new();
    let mut found = false;
    unsafe {
        let mut format = 0;
        loop {
            format = EnumClipboardFormats(format);
            if format == 0 {
                break;
            }
            found = true;
            // GDI handles are not HGLOBAL allocations. Passing them to GlobalSize
            // can trigger a heap failure. DIB is sufficient to restore bitmap data.
            if matches!(format, 2 | 3 | 9 | 14 | 128 | 130 | 131 | 142)
                || (0x200..=0x3ff).contains(&format)
            {
                continue;
            }
            if let Ok(h) = GetClipboardData(format) {
                let m = HGLOBAL(h.0);
                let len = GlobalSize(m);
                if len == 0 || len > 64 * 1024 * 1024 {
                    continue;
                }
                let p = GlobalLock(m);
                if !p.is_null() {
                    formats.push((
                        format,
                        std::slice::from_raw_parts(p as *const u8, len).to_vec(),
                    ));
                    let _ = GlobalUnlock(m);
                }
            }
        }
        let _ = CloseClipboard();
    }
    if found && formats.is_empty() {
        return Err("当前剪贴板格式无法安全保存，已取消选词以保留其内容".into());
    }
    Ok(ClipboardSnapshot { formats })
}
pub fn clipboard_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
pub fn foreground_identity() -> Option<(u32, u32)> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        Some((hwnd.0 as usize as u32, pid))
    }
}
impl ClipboardSnapshot {
    pub fn restore(&self, expected: u32) -> Result<(), String> {
        if clipboard_sequence() != expected {
            return Ok(());
        }
        open_clip()?;
        let result = (|| unsafe {
            if GetClipboardSequenceNumber() != expected {
                return Ok(());
            }
            EmptyClipboard().map_err(|e| e.to_string())?;
            for (format, data) in &self.formats {
                put_format(*format, data)?
            }
            Ok(())
        })();
        let _ = unsafe { CloseClipboard() };
        result
    }
}
