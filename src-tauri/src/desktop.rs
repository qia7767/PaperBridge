//! Portable desktop API. Platform compatibility details stay in platform/.
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{LazyLock, Mutex, OnceLock},
};
use tauri::Emitter;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};
#[cfg(windows)]
#[path = "platform/windows.rs"]
mod windows_compat;
#[cfg(windows)]
#[path = "platform/windows_ocr.rs"]
pub(crate) mod windows_ocr_backend;
pub static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
pub struct CaptureExclusion {
    #[cfg(windows)]
    _native: windows_compat::CaptureExclusion,
}
pub fn exclude_capture(window: &tauri::WebviewWindow) -> Option<CaptureExclusion> {
    #[cfg(windows)]
    {
        let hwnd = window.hwnd().ok()?;
        Some(CaptureExclusion {
            _native: windows_compat::exclude_capture(hwnd.0 as isize)?,
        })
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        None
    }
}
pub fn flush_capture() {
    #[cfg(windows)]
    windows_compat::flush_capture();
}
pub fn executable(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}
pub fn runtime_path() -> Result<PathBuf, String> {
    Ok(crate::root()?
        .join("runtime")
        .join(executable("PaperBridge-runtime")))
}
pub fn easy_python() -> Result<PathBuf, String> {
    if let Some(path) = crate::config::read()?
        .get("easyocr_python_path")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    {
        return Ok(path);
    }
    Ok(crate::root()?.join(if cfg!(windows) {
        "models/easyocr/python/python.exe"
    } else {
        "models/easyocr/python/bin/python3"
    }))
}
pub trait DesktopCommandExt {
    fn background(&mut self) -> &mut Self;
    fn inference_background(&mut self) -> &mut Self;
}
pub fn open_external(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::{
            core::PCWSTR,
            Win32::UI::{
                Shell::{
                    ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
                },
                WindowsAndMessaging::SW_SHOWNORMAL,
            },
        };
        let file: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
        let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        unsafe { ShellExecuteExW(&mut info) }.map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    {
        let mut command = std::process::Command::new(if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        });
        command.arg(target).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}
impl DesktopCommandExt for Command {
    fn inference_background(&mut self) -> &mut Self {
        self.background();
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            self.creation_flags(0x08000000 | 0x00004000); // Hidden, BELOW_NORMAL_PRIORITY_CLASS.
        }
        self.env("OMP_NUM_THREADS", "2")
            .env("OPENBLAS_NUM_THREADS", "2")
            .env("MKL_NUM_THREADS", "2")
    }
    fn background(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            self.creation_flags(0x08000000);
        }
        self
    }
}
pub fn track_child(child: &Child) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        windows_compat::assign_job(child.as_raw_handle())?;
    }
    #[cfg(not(windows))]
    let _ = child;
    Ok(())
}
pub fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| "随机数生成失败")?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
pub fn chinese_script(text: &str, traditional: bool) -> Result<String, String> {
    Ok(zhconv::zhconv(
        text,
        if traditional {
            zhconv::Variant::ZhHant
        } else {
            zhconv::Variant::ZhHans
        },
    ))
}
pub fn credential_read(target: &str) -> Option<(String, String)> {
    if let Ok(secret) = keyring::Entry::new("PaperBridge", target).and_then(|e| e.get_password()) {
        return Some((
            target
                .strip_prefix("PaperBridge.API/")
                .unwrap_or(target)
                .to_owned(),
            secret,
        ));
    }
    #[cfg(windows)]
    {
        return windows_compat::credential_read(target);
    }
    #[cfg(not(windows))]
    None
}
pub fn credential_write(target: &str, _name: &str, secret: &str) -> Result<(), String> {
    keyring::Entry::new("PaperBridge", target)
        .and_then(|e| e.set_password(secret))
        .map_err(|_| "无法保存系统凭据，请检查钥匙串或密钥环服务".to_owned())
}
static CLIPBOARD: LazyLock<Mutex<Option<arboard::Clipboard>>> = LazyLock::new(|| Mutex::new(None));
pub(crate) fn with_clipboard<T>(
    action: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
) -> Result<T, String> {
    let mut slot = CLIPBOARD.lock().map_err(|_| "剪贴板正在使用中")?;
    if slot.is_none() {
        *slot = Some(arboard::Clipboard::new().map_err(|e| format!("无法打开剪贴板：{e}"))?)
    }
    action(slot.as_mut().unwrap()).map_err(|e| format!("剪贴板操作失败：{e}"))
}
pub fn clipboard_text() -> Result<String, String> {
    with_clipboard(|c| c.get_text())
}
pub fn set_clipboard(text: &str) -> Result<(), String> {
    with_clipboard(|c| {
        c.set_text(text)?;
        crate::clipboard::mark_text(text);
        Ok(())
    })
}
pub fn copy_text(text: &str) -> Result<(), String> {
    set_clipboard(text)?;
    crate::config::record("copy", json!({"text":text}))
}
#[cfg(windows)]
pub use windows_compat::{clipboard_sequence, snapshot_clipboard};
#[cfg(not(windows))]
pub struct ClipboardSnapshot {
    text: Option<String>,
    image: Option<arboard::ImageData<'static>>,
}
#[cfg(not(windows))]
pub fn clipboard_sequence() -> u32 {
    use sha2::{Digest, Sha256};
    let text = clipboard_text().unwrap_or_default();
    let bytes = Sha256::digest(text.as_bytes());
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}
#[cfg(not(windows))]
pub fn snapshot_clipboard() -> Result<ClipboardSnapshot, String> {
    with_clipboard(|c| {
        let text = c.get_text().ok();
        let image = c.get_image().ok().map(|i| arboard::ImageData {
            width: i.width,
            height: i.height,
            bytes: std::borrow::Cow::Owned(i.bytes.into_owned()),
        });
        Ok(ClipboardSnapshot { text, image })
    })
}
#[cfg(not(windows))]
impl ClipboardSnapshot {
    pub fn restore(&self, expected: u32) -> Result<(), String> {
        if clipboard_sequence() != expected {
            return Ok(());
        }
        with_clipboard(|c| {
            if let Some(image) = &self.image {
                c.set_image(image.clone())
            } else if let Some(text) = &self.text {
                c.set_text(text)
            } else {
                c.clear()
            }
        })
    }
}
pub fn foreground() -> Option<(u32, u32)> {
    #[cfg(windows)]
    {
        return windows_compat::foreground_identity();
    }
    #[cfg(not(windows))]
    {
        xcap::Window::all()
            .ok()?
            .into_iter()
            .find(|w| w.is_focused().unwrap_or(false))
            .and_then(|w| Some((w.id().ok()?, w.pid().ok()?)))
    }
}
pub fn wait_for_modifiers_released() -> Result<(), String> {
    #[cfg(windows)]
    windows_compat::wait_for_modifiers_released()?;
    Ok(())
}
pub fn chord(code: u16) -> Result<(), String> {
    checked_chord(code, || Ok(()))
}
// A shortcut can remain held while inference finishes. Validate the destination
// after waiting, immediately before any synthetic key is sent.
fn guarded_shortcut(
    wait: impl FnOnce() -> Result<(), String>,
    validate: impl FnOnce() -> Result<(), String>,
    send: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    wait()?;
    validate()?;
    send()
}
pub fn checked_chord(
    code: u16,
    validate: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    use enigo::{Direction, Enigo, Key, Keyboard, Settings};
    let key = char::from_u32(code as u32)
        .ok_or("按键无效")?
        .to_ascii_lowercase();
    let mut enigo = Enigo::new(&Settings::default())
        .map_err(|e| format!("无法连接输入服务，请检查辅助功能权限：{e}"))?;
    let modifier = if cfg!(target_os = "macos") {
        Key::Meta
    } else {
        Key::Control
    };
    let letter = if cfg!(windows) {
        Key::Other(u32::from(code))
    } else {
        Key::Unicode(key)
    };
    let mut sending = false;
    let run = guarded_shortcut(wait_for_modifiers_released, validate, || {
        sending = true;
        // Do not manufacture key-up events for the user's shortcuts: releasing
        // Ctrl before Alt can activate the target application's menu instead of Copy.
        enigo
            .key(modifier, Direction::Press)
            .map_err(|e| e.to_string())?;
        // Windows shortcuts need the virtual letter key, never Unicode text input
        // (IME layouts may fall back to VK_PACKET for Unicode characters).
        enigo
            .key(letter, Direction::Press)
            .map_err(|e| e.to_string())?;
        std::thread::sleep(std::time::Duration::from_millis(20));
        enigo
            .key(letter, Direction::Release)
            .map_err(|e| e.to_string())?;
        enigo
            .key(modifier, Direction::Release)
            .map_err(|e| e.to_string())
    })
    .map_err(|e| format!("无法向目标应用发送按键：{e}"));
    if sending && run.is_err() {
        let _ = enigo.key(letter, Direction::Release);
        let _ = enigo.key(modifier, Direction::Release);
    }
    run
}
// EmptyClipboard can increment the sequence before a target publishes its text.
// A sequence change alone is therefore insufficient evidence of a completed copy.
fn poll_selection_copy(
    previous: u32,
    mut read: impl FnMut() -> Option<(u32, String, u32)>,
    mut pause: impl FnMut(),
) -> Option<(u32, String)> {
    for _ in 0..60 {
        if let Some((before, text, after)) = read() {
            if before != previous && before == after && !text.trim().is_empty() {
                return Some((after, text));
            }
        }
        pause();
    }
    None
}
pub fn copied_selection(previous: u32) -> Option<(u32, String)> {
    poll_selection_copy(
        previous,
        || {
            let before = clipboard_sequence();
            if before == previous {
                return None;
            }
            let text = clipboard_text().ok()?;
            Some((before, text, clipboard_sequence()))
        },
        || std::thread::sleep(std::time::Duration::from_millis(20)),
    )
}
pub fn autostart(enabled: bool) -> Result<(), String> {
    let app = APP.get().ok_or("应用尚未启动")?;
    #[cfg(windows)]
    {
        crate::startup::set(enabled, app.package_info().name.clone())
    }
    #[cfg(not(windows))]
    {
        use tauri_plugin_autostart::ManagerExt;
        let manager = app.autolaunch();
        if enabled {
            manager.enable()
        } else {
            manager.disable()
        }
        .map_err(|e| format!("更新启动设置失败：{e}"))
    }
}
pub fn windows_ocr(path: &Path, language: &str) -> Result<Value, String> {
    #[cfg(windows)]
    {
        windows_ocr_backend::recognize(path, language)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, language);
        Err("Windows OCR 仅在 Windows 可用，请选择 RapidOCR、EasyOCR 或 Tesseract".into())
    }
}
pub fn windows_languages() -> Vec<String> {
    #[cfg(windows)]
    {
        struct Apartment(bool);
        impl Drop for Apartment {
            fn drop(&mut self) {
                if self.0 {
                    unsafe { windows::Win32::System::WinRT::RoUninitialize() }
                }
            }
        }
        let _apartment = Apartment(
            unsafe {
                windows::Win32::System::WinRT::RoInitialize(
                    windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
                )
            }
            .is_ok(),
        );
        let languages = windows::Media::Ocr::OcrEngine::AvailableRecognizerLanguages()
            .map(|v| {
                v.into_iter()
                    .filter_map(|l| l.LanguageTag().ok().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        crate::windows_packages::merge_languages(languages)
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}
const BINDINGS: &[(&str, &str)] = &[
    ("copy_hotkey", "copy"),
    ("translate_hotkey", "screenshot"),
    ("fullscreen_translate_hotkey", "fullscreen"),
    ("translate_selection_hotkey", "selection"),
    ("toggle_window_hotkey", "toggle"),
    ("game_translate_hotkey", "dynamic"),
    ("dynamic_capture_hotkey", "dynamic_capture"),
];
static HOTKEY_CHANGE: Mutex<()> = Mutex::new(());
static ACTIVE: Mutex<Vec<(Shortcut, String)>> = Mutex::new(Vec::new());
pub fn parse_hotkey(value: &str) -> Result<Shortcut, String> {
    if !value.contains('+') {
        return Err("快捷键需要组合键".into());
    }
    value.parse().map_err(|_| "快捷键格式无效".into())
}
fn bindings(c: &Value) -> Result<Vec<(Shortcut, String)>, String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for (key, action) in BINDINGS {
        let value = c[*key].as_str().unwrap_or("");
        if value.is_empty() {
            continue;
        }
        let shortcut = parse_hotkey(value)?;
        if !seen.insert(shortcut.id()) {
            return Err(format!("快捷键重复：{value}"));
        }
        out.push((shortcut, (*action).to_owned()));
    }
    Ok(out)
}
static HOTKEY_STATUS: LazyLock<Mutex<Value>> =
    LazyLock::new(|| Mutex::new(json!({"registered":[],"errors":[]})));
pub fn hotkey_status() -> Value {
    HOTKEY_STATUS.lock().map(|v| v.clone()).unwrap_or(json!({}))
}
fn report_hotkeys(active: &[(Shortcut, String)], errors: &[String]) {
    let value = json!({"registered":active.iter().map(|(s,a)|json!({"shortcut":s.into_string(),"action":a})).collect::<Vec<_>>(),"errors":errors});
    if let Ok(mut status) = HOTKEY_STATUS.lock() {
        *status = value.clone();
    }
    if let Ok(root) = crate::root() {
        let _ = crate::config::atomic(&root.join("data/hotkeys-status.json"), &value);
    }
}
fn install_hotkeys(c: &Value, partial: bool) -> Result<(), String> {
    let desired = bindings(c)?;
    let Some(app) = APP.get() else { return Ok(()) };
    let _change = HOTKEY_CHANGE.lock().map_err(|_| "快捷键正在使用中")?;
    let mut active = ACTIVE.lock().map_err(|_| "快捷键正在使用中")?.clone();
    if !partial && *active == desired {
        return Ok(());
    }
    let manager = app.global_shortcut();
    manager.unregister_all().map_err(|e| e.to_string())?;
    let mut registered = Vec::new();
    let mut errors = Vec::new();
    for (shortcut, action) in &desired {
        match manager.register(*shortcut) {
            Ok(()) => registered.push((*shortcut, action.clone())),
            Err(e) => {
                let _ = e;
                let name = match action.as_str() {
                    "screenshot" => "截图翻译",
                    "selection" => "划词翻译",
                    "copy" => "截图识字",
                    "fullscreen" => "全屏翻译",
                    "dynamic" => "实时翻译",
                    "dynamic_capture" => "立即截图翻译",
                    "replace" => "替换选区",
                    _ => "显示/隐藏窗口",
                };
                let combo = shortcut
                    .into_string()
                    .replace("control", "Ctrl")
                    .replace("alt", "Alt")
                    .replace("shift", "Shift")
                    .replace("Key", "");
                let detail = format!("{name}的快捷键 {combo} 已被占用，请在设置中更换或清空");
                errors.push(detail.clone());
                if !partial {
                    let _ = manager.unregister_all();
                    for (old, _) in active.iter() {
                        let _ = manager.register(*old);
                    }
                    report_hotkeys(&active, &errors);
                    return Err(format!("快捷键注册失败：{detail}"));
                }
            }
        }
    }
    active = registered;
    *ACTIVE.lock().map_err(|_| "快捷键正在使用中")? = active.clone();
    report_hotkeys(&active, &errors);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!("部分快捷键被占用：{}", errors.join("；")))
    }
}
pub fn configure_hotkeys(c: &Value) -> Result<(), String> {
    install_hotkeys(c, false)
}
pub fn start_hotkeys(app: tauri::AppHandle) -> Result<(), String> {
    let _ = APP.set(app);
    install_hotkeys(&crate::config::read()?, true)
}
pub fn hotkey_event(app: &tauri::AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state() != ShortcutState::Pressed {
        return;
    }
    let action = ACTIVE.lock().ok().and_then(|list| {
        list.iter()
            .find(|(s, _)| s == shortcut)
            .map(|(_, a)| a.clone())
    });
    if let Some(action) = action {
        if let Ok(root) = crate::root() {
            let _ = crate::config::atomic(
                &root.join("data/last-hotkey.json"),
                &json!({"action":action,"time":chrono::Local::now().to_rfc3339()}),
            );
        }
        let app = app.clone();
        std::thread::spawn(move || {
            if let Err(e) = crate::capture::dispatch(&app, &action) {
                let _ = app.emit("runtime-error", e);
            }
        });
    }
}
pub fn shutdown() {
    if let Ok(mut slot) = CLIPBOARD.lock() {
        slot.take();
    }
}
pub fn stop_children() {
    #[cfg(windows)]
    windows_compat::stop_children();
}
pub fn open_language_settings() -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg("ms-settings:regionlanguage")
            .background()
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("请使用系统语言设置；RapidOCR 无需安装系统 OCR 语言包".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changed_target_during_shortcut_wait_never_receives_a_paste() {
        use std::cell::Cell;
        for change_focus in [true, false] {
            let focus = Cell::new(1);
            let sequence = Cell::new(7);
            let sent = Cell::new(false);
            let result = guarded_shortcut(
                || {
                    if change_focus {
                        focus.set(2);
                    } else {
                        sequence.set(8);
                    }
                    Ok(())
                },
                || {
                    if focus.get() != 1 || sequence.get() != 7 {
                        Err("destination changed".into())
                    } else {
                        Ok(())
                    }
                },
                || {
                    sent.set(true);
                    Ok(())
                },
            );
            assert!(result.is_err());
            assert!(!sent.get());
        }
        let sent = Cell::new(false);
        assert!(guarded_shortcut(
            || Ok(()),
            || Ok(()),
            || {
                sent.set(true);
                Ok(())
            }
        )
        .is_ok());
        assert!(sent.get());
    }
    #[test]
    fn copy_waits_for_nonempty_stable_text_after_empty_and_busy_events() {
        let mut observations = std::collections::VecDeque::from([
            None,
            Some((8, String::new(), 8)),
            Some((9, "stale".into(), 10)),
            Some((10, "selected text".into(), 10)),
        ]);
        assert_eq!(
            poll_selection_copy(7, || observations.pop_front().flatten(), || {}),
            Some((10, "selected text".into()))
        );
        assert_eq!(
            poll_selection_copy(7, || Some((8, String::new(), 8)), || {}),
            None
        );
    }
    #[test]
    fn default_shortcuts_and_duplicate_rejection() {
        let c = crate::config::defaults();
        assert_eq!(bindings(&c).unwrap().len(), 6);
        assert!(bindings(&c)
            .unwrap()
            .iter()
            .any(|(key, action)| action == "dynamic_capture"
                && *key == parse_hotkey("Ctrl+Alt+Enter").unwrap()));
        let mut c = c;
        // Ignore this temporarily hidden feature even in an older saved config.
        c["translate_replace_selection_hotkey"] = c["translate_hotkey"].clone();
        assert!(bindings(&c)
            .unwrap()
            .iter()
            .all(|(_, action)| action != "replace"));
        c["copy_hotkey"] = c["translate_hotkey"].clone();
        assert!(bindings(&c).is_err());
        assert!(parse_hotkey("Ctrl+Shift+Space").is_ok());
    }
    #[test]
    fn scripts_preserve_formulas() {
        let value = chinese_script("机器学习 E=mc² [27]", true).unwrap();
        assert!(value.starts_with("機器學習"));
        assert!(value.contains("E=mc² [27]"));
    }
}
