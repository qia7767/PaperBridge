//! Optional Windows OCR servicing. Shared OCR engines do not depend on this module.
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};
static CONFIRMED: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
pub fn tag_matches(code: &str, tag: &str) -> bool {
    if code == "zh" {
        ["zh-CN", "zh-Hans-CN"]
            .iter()
            .any(|t| tag.eq_ignore_ascii_case(t))
    } else if code == "zht" {
        ["zh-TW", "zh-Hant-TW", "zh-HK", "zh-Hant-HK"]
            .iter()
            .any(|t| tag.eq_ignore_ascii_case(t))
    } else {
        language_tag(code).is_ok_and(|t| t.eq_ignore_ascii_case(tag))
    }
}
pub fn merge_languages(mut languages: Vec<String>) -> Vec<String> {
    if let Ok(states) = CONFIRMED.lock() {
        for (code, state) in states.iter() {
            languages.retain(|tag| !tag_matches(code, tag));
            if state == "Installed" {
                if let Ok(tag) = language_tag(code) {
                    languages.push(tag.into());
                }
            }
        }
    }
    languages
}
pub fn pending_languages() -> Vec<String> {
    CONFIRMED
        .lock()
        .map(|s| {
            s.iter()
                .filter(|(_, v)| v.contains("Pending"))
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default()
}
pub fn language_tag(code: &str) -> Result<&'static str, String> {
    match code {
        "en" => Ok("en-US"),
        "zh" => Ok("zh-CN"),
        "zht" => Ok("zh-TW"),
        "ja" => Ok("ja-JP"),
        "ko" => Ok("ko-KR"),
        "de" => Ok("de-DE"),
        "fr" => Ok("fr-FR"),
        "ru" => Ok("ru-RU"),
        "es" => Ok("es-ES"),
        "it" => Ok("it-IT"),
        "pt" => Ok("pt-BR"),
        "ar" => Ok("ar-SA"),
        _ => Err("此语言暂不支持 Windows OCR 安装".into()),
    }
}
pub fn plan(action: &str, codes: &[String]) -> Result<Vec<String>, String> {
    if !["install", "remove"].contains(&action) || codes.is_empty() || codes.len() > 12 {
        return Err("Windows OCR 操作无效".into());
    }
    let mut result = Vec::new();
    for code in codes {
        let tag = language_tag(code)?;
        if action == "install" {
            let basic = format!("Language.Basic~~~{tag}~0.0.1.0");
            if !result.contains(&basic) {
                result.push(basic);
            }
        }
        let ocr = format!("Language.OCR~~~{tag}~0.0.1.0");
        if !result.contains(&ocr) {
            result.push(ocr);
        }
    }
    Ok(result)
}
#[cfg(windows)]
mod native {
    use super::*;
    use crate::system::DesktopCommandExt;
    use std::{
        fs,
        io::{Read, Write},
        path::{Path, PathBuf},
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::CloseHandle,
            System::Threading::WaitForSingleObject,
            UI::{
                Shell::{
                    ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
                },
                WindowsAndMessaging::SW_HIDE,
            },
        },
    };
    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(Some(0)).collect()
    }
    fn job_dir(id: &str) -> Result<PathBuf, String> {
        if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("安装任务标识无效".into());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(exe
            .parent()
            .ok_or("程序目录无效")?
            .join("data/windows-ocr-jobs")
            .join(id))
    }
    fn dism() -> Result<PathBuf, String> {
        let path = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .ok_or("未找到 Windows 目录")?
            .join("System32/dism.exe");
        if !path.is_file() {
            return Err("Windows DISM 组件缺失".into());
        }
        Ok(path)
    }
    fn command(folder: &Path) -> Result<Command, String> {
        let mut cmd = Command::new(dism()?);
        cmd.background()
            .args(["/Online", "/English", "/NoRestart"])
            .arg(format!("/LogPath:{}", folder.join("dism.log").display()))
            .arg(format!("/ScratchDir:{}", folder.join("scratch").display()));
        Ok(cmd)
    }
    fn state(folder: &Path, capability: &str) -> Result<String, String> {
        let output = command(folder)?
            .arg("/Get-CapabilityInfo")
            .arg(format!("/CapabilityName:{capability}"))
            .output()
            .map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() {
            return Err(format!("Windows 无法查询组件 {capability}；此系统可能不提供该组件。详情见安装任务中的 dism.log"));
        }
        text.lines()
            .find_map(|line| {
                line.split_once(':')
                    .filter(|(k, _)| k.trim() == "State")
                    .map(|(_, v)| v.trim().to_owned())
            })
            .ok_or("Windows 未返回组件状态".into())
    }
    fn progress(folder: &Path, message: &str) {
        let _ = crate::config::atomic(&folder.join("progress.json"), &json!({"message":message}));
    }
    fn service(
        folder: &Path,
        action: &str,
        capability: &str,
        index: usize,
        total: usize,
    ) -> Result<bool, String> {
        let mut child = command(folder)?
            .arg(if action == "install" {
                "/Add-Capability"
            } else {
                "/Remove-Capability"
            })
            .arg(format!("/CapabilityName:{capability}"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut stderr = child.stderr.take().ok_or("无法读取 Windows 安装输出")?;
        let error_reader = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stderr.read_to_end(&mut bytes);
            bytes
        });
        let mut stdout = child.stdout.take().ok_or("无法读取 Windows 安装进度")?;
        let mut log = fs::File::create(folder.join(format!("step-{index}.log")))
            .map_err(|e| e.to_string())?;
        let mut chunk = [0u8; 4096];
        let mut pending = String::new();
        let mut last = Instant::now();
        loop {
            let count = stdout.read(&mut chunk).map_err(|e| e.to_string())?;
            if count == 0 {
                break;
            }
            let _ = log.write_all(&chunk[..count]);
            pending.push_str(&String::from_utf8_lossy(&chunk[..count]));
            if last.elapsed() > Duration::from_millis(350) {
                let percent = pending.rfind('%').and_then(|end| {
                    let s = &pending[..end];
                    let start = s
                        .rfind(|c: char| !c.is_ascii_digit() && c != '.')
                        .map_or(0, |i| i + 1);
                    s[start..].parse::<f64>().ok()
                });
                progress(
                    folder,
                    &format!(
                        "{} Windows OCR 组件 {}/{}：{}{}",
                        if action == "install" {
                            "正在安装"
                        } else {
                            "正在移除"
                        },
                        index + 1,
                        total,
                        capability,
                        percent.map(|p| format!(" · {p:.0}%")).unwrap_or_default()
                    ),
                );
                last = Instant::now();
            }
            if pending.len() > 8192 {
                pending.clear();
            }
        }
        let exit = child.wait().map_err(|e| e.to_string())?;
        if let Ok(bytes) = error_reader.join() {
            let _ = log.write_all(&bytes);
        }
        let restart = exit.code() == Some(3010);
        if !exit.success() && !restart {
            return Err(format!(
                "Windows 组件{}失败（错误码 {}）。请检查 Windows Update；详情见 {}",
                if action == "install" {
                    "安装"
                } else {
                    "移除"
                },
                exit.code().unwrap_or(-1),
                folder.join("dism.log").display()
            ));
        }
        Ok(restart)
    }
    pub fn helper(action: &str, codes: &[String], id: &str) -> Result<Value, String> {
        let capabilities = plan(action, codes)?;
        let folder = job_dir(id)?;
        fs::create_dir_all(folder.join("scratch")).map_err(|e| e.to_string())?;
        // Reject unsupported OCR packs before installing any dependency.
        for code in codes {
            let tag = language_tag(code)?;
            state(&folder, &format!("Language.OCR~~~{tag}~0.0.1.0"))?;
        }
        let mut restart = false;
        for (index, capability) in capabilities.iter().enumerate() {
            progress(
                &folder,
                &format!(
                    "正在检查 Windows 组件 {}/{}：{capability}",
                    index + 1,
                    capabilities.len()
                ),
            );
            let before = state(&folder, capability)?;
            if action == "install" && before == "Installed"
                || action == "remove" && before == "Not Present"
            {
                continue;
            }
            restart |= service(&folder, action, capability, index, capabilities.len())?;
            let after = state(&folder, capability)?;
            if after.contains("Pending") {
                restart = true;
            } else if action == "install" && after != "Installed"
                || action == "remove" && after == "Installed"
            {
                return Err(format!("Windows 尚未完成组件操作：{capability}（{after}）"));
            }
        }
        let available = crate::system::windows_languages();
        let mut states = json!({});
        for code in codes {
            let tag = language_tag(code)?;
            let mut value = state(&folder, &format!("Language.OCR~~~{tag}~0.0.1.0"))?;
            if action == "install"
                && value == "Installed"
                && !available.iter().any(|tag| tag_matches(code, tag))
            {
                value = "Install Pending".into();
                restart = true;
            }
            states[code] = json!(value);
        }
        Ok(
            json!({"ok":true,"restart_required":restart,"states":states,"log":folder.join("dism.log")}),
        )
    }
    pub fn run(action: &str, codes: &[String]) -> Result<Value, String> {
        plan(action, codes)?;
        let installed = crate::system::windows_languages();
        if action == "install"
            && codes.iter().all(|code| {
                let tag = language_tag(code).unwrap();
                installed.iter().any(|l| {
                    l.eq_ignore_ascii_case(tag)
                        || code == "zh" && l.eq_ignore_ascii_case("zh-Hans-CN")
                        || code == "zht"
                            && (l.eq_ignore_ascii_case("zh-Hant-TW")
                                || l.eq_ignore_ascii_case("zh-HK"))
                })
            })
        {
            return Ok(json!({"ok":true,"already_installed":true}));
        }
        let id = crate::id();
        let folder = job_dir(&id)?;
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let path = wide(&exe.to_string_lossy());
        let verb = wide("runas");
        let args = wide(&format!(
            "--windows-ocr-task {action} {} {id}",
            codes.join(",")
        ));
        let directory = wide(&exe.parent().unwrap().to_string_lossy());
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(path.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            lpDirectory: PCWSTR(directory.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        unsafe { ShellExecuteExW(&mut info) }.map_err(|e| {
            if e.code().0 as u32 & 0xffff == 1223 {
                "已取消 Windows 管理员授权".into()
            } else {
                format!("无法启动 Windows OCR 安装：{e}")
            }
        })?;
        struct Handle(windows::Win32::Foundation::HANDLE);
        impl Drop for Handle {
            fn drop(&mut self) {
                let _ = unsafe { CloseHandle(self.0) };
            }
        }
        let process = Handle(info.hProcess);
        let mut previous = String::new();
        let started = Instant::now();
        loop {
            if let Ok(bytes) = fs::read(folder.join("progress.json")) {
                if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                    let text = v["message"].as_str().unwrap_or("");
                    if text != previous {
                        previous = text.into();
                        if let Some(app) = crate::system::APP.get() {
                            use tauri::Emitter;
                            let _ = app.emit("model-progress", v);
                        }
                    }
                }
            }
            let wait = unsafe { WaitForSingleObject(process.0, 250) }.0;
            if wait == 0 {
                break;
            }
            if wait != 258 {
                return Err("无法等待 Windows 组件安装结果".into());
            }
            if started.elapsed() > Duration::from_secs(7200) {
                return Err(format!(
                    "Windows 组件服务仍在后台处理，详情见 {}",
                    folder.display()
                ));
            }
        }
        let value: Value = serde_json::from_slice(
            &fs::read(folder.join("result.json"))
                .map_err(|_| "Windows 安装进程提前退出，未返回结果")?,
        )
        .map_err(|_| "Windows 安装结果无效")?;
        if value["ok"] != true {
            return Err(value["error"]
                .as_str()
                .unwrap_or("Windows OCR 安装失败")
                .into());
        }
        if let Some(states) = value["states"].as_object() {
            if let Ok(mut confirmed) = CONFIRMED.lock() {
                for (code, state) in states {
                    if let Some(s) = state.as_str() {
                        confirmed.insert(code.clone(), s.into());
                    }
                }
            }
        }
        Ok(value)
    }
    pub fn dispatch(args: &[String]) -> bool {
        if args.get(1).map(String::as_str) != Some("--windows-ocr-task") {
            return false;
        }
        if args.len() != 5 {
            return true;
        }
        let codes = args[3].split(',').map(str::to_owned).collect::<Vec<_>>();
        let result =
            helper(&args[2], &codes, &args[4]).unwrap_or_else(|e| json!({"ok":false,"error":e}));
        if let Ok(folder) = job_dir(&args[4]) {
            let _ = crate::config::atomic(&folder.join("result.json"), &result);
        }
        true
    }
}
pub fn manage(action: &str, codes: &[String]) -> Result<Value, String> {
    #[cfg(windows)]
    {
        native::run(action, codes)
    }
    #[cfg(not(windows))]
    {
        let _ = (action, codes);
        Err("Windows OCR 组件仅适用于 Windows".into())
    }
}
pub fn dispatch(args: &[String]) -> bool {
    #[cfg(windows)]
    {
        native::dispatch(args)
    }
    #[cfg(not(windows))]
    {
        let _ = args;
        false
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn only_selected_ocr_and_required_basic_are_serviced() {
        let codes = vec!["en".into(), "zht".into()];
        assert_eq!(
            super::plan("install", &codes).unwrap(),
            [
                "Language.Basic~~~en-US~0.0.1.0",
                "Language.OCR~~~en-US~0.0.1.0",
                "Language.Basic~~~zh-TW~0.0.1.0",
                "Language.OCR~~~zh-TW~0.0.1.0"
            ]
        );
        assert!(super::plan("remove", &codes)
            .unwrap()
            .iter()
            .all(|s| s.starts_with("Language.OCR")));
        assert!(super::plan("install", &["en;exit".into()]).is_err());
        assert!(super::plan("install", &[]).is_err());
        assert!(super::plan("invalid", &codes).is_err());
    }
}
