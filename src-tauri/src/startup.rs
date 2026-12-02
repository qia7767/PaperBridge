//! Windows startup uses a per-user Shell Link, never a new Run registration.
use std::{
    fs,
    path::{Path, PathBuf},
};
use windows::{
    core::{w, Interface, HSTRING},
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND},
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ,
            },
            Registry::{
                RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, HKEY,
                HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
            },
        },
        UI::Shell::{
            FOLDERID_Startup, IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT,
            SLGP_RAWPATH,
        },
    },
};
const LINK_NAME: &str = "PaperBridge.lnk";
const MARKER: &str = "PaperBridge startup";
const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
struct Apartment;
impl Apartment {
    fn new() -> Result<Self, String> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() }
            .map_err(|e| e.to_string())?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
#[derive(Debug)]
struct LinkData {
    target: PathBuf,
    arguments: String,
    directory: PathBuf,
    description: String,
}
fn decode(value: &[u16]) -> String {
    String::from_utf16_lossy(&value[..value.iter().position(|c| *c == 0).unwrap_or(value.len())])
}
fn normalized(value: &str) -> String {
    let value = value.replace('/', "\\");
    let value = if let Some(tail) = value.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{tail}")
    } else {
        value.strip_prefix(r"\\?\").unwrap_or(&value).to_owned()
    };
    value.trim_end_matches('\\').to_lowercase()
}
fn same_path(a: &Path, b: &Path) -> bool {
    normalized(&a.to_string_lossy()) == normalized(&b.to_string_lossy())
}
fn own_target(target: &Path, current: &Path) -> bool {
    if same_path(target, current) {
        return true;
    }
    let (Some(parent), Some(folder)) = (target.parent(), current.parent()) else {
        return false;
    };
    same_path(parent, folder)
        && target
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| {
                [
                    "paperbridge.exe",
                    "paperbridge-ui.exe",
                    "研译.exe",
                    "paperbridge-next.exe",
                    "paperbridge-hymt3-preview.exe",
                    "paperbridge-next-preview.exe",
                    "paperbridge-style-preview.exe",
                ]
                .contains(&name.to_lowercase().as_str())
            })
}
fn legacy_owned(command: &str, current: &Path) -> bool {
    let command = command.trim();
    let Some(path) = command.strip_suffix(" --startup") else {
        return false;
    };
    let path = path
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(path);
    own_target(Path::new(path), current)
}
fn startup_folder() -> Result<PathBuf, String> {
    let value = unsafe { SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None) }
        .map_err(|e| e.to_string())?;
    let path = unsafe { value.to_string() };
    unsafe { CoTaskMemFree(Some(value.0.cast())) };
    path.map(PathBuf::from).map_err(|e| e.to_string())
}
fn shell_link() -> Result<IShellLinkW, String> {
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.map_err(|e| e.to_string())
}
fn read_link(path: &Path) -> Result<LinkData, String> {
    let link = shell_link()?;
    let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
    let mut target = vec![0; 32768];
    let mut directory = vec![0; 32768];
    let mut arguments = vec![0; 2048];
    let mut description = vec![0; 512];
    unsafe {
        file.Load(&HSTRING::from(path.as_os_str()), STGM_READ)
            .map_err(|e| e.to_string())?;
        link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .map_err(|e| e.to_string())?;
        link.GetArguments(&mut arguments)
            .map_err(|e| e.to_string())?;
        link.GetWorkingDirectory(&mut directory)
            .map_err(|e| e.to_string())?;
        link.GetDescription(&mut description)
            .map_err(|e| e.to_string())?;
    }
    Ok(LinkData {
        target: PathBuf::from(decode(&target)),
        arguments: decode(&arguments),
        directory: PathBuf::from(decode(&directory)),
        description: decode(&description),
    })
}
fn write_link(path: &Path, executable: &Path) -> Result<(), String> {
    let link = shell_link()?;
    let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
    let exe = HSTRING::from(executable.as_os_str());
    let folder = HSTRING::from(executable.parent().ok_or("找不到程序目录")?.as_os_str());
    unsafe {
        link.SetPath(&exe).map_err(|e| e.to_string())?;
        link.SetArguments(w!("--startup"))
            .map_err(|e| e.to_string())?;
        link.SetWorkingDirectory(&folder)
            .map_err(|e| e.to_string())?;
        link.SetDescription(&HSTRING::from(MARKER))
            .map_err(|e| e.to_string())?;
        link.SetIconLocation(&exe, 0).map_err(|e| e.to_string())?;
        file.Save(&HSTRING::from(path.as_os_str()), true)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn atomic_link(path: &Path, executable: &Path) -> Result<(), String> {
    let temp = path.with_file_name(format!(".paperbridge-startup-{}.tmp", crate::id()));
    let result = write_link(&temp, executable)
        .and_then(|_| fs::rename(&temp, path).map_err(|e| e.to_string()));
    let _ = fs::remove_file(temp);
    result
}
fn sync_link(
    path: &Path,
    executable: &Path,
    enabled: bool,
    cleanup: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let old = if path.try_exists().map_err(|e| e.to_string())? {
        let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 1024 * 1024 {
            return Err("启动文件夹中已有同名的其他文件，已保留原文件".into());
        }
        let data = read_link(path).map_err(|_| "启动文件夹中已有同名的其他文件，已保留原文件")?;
        if data.description != MARKER
            && !(own_target(&data.target, executable)
                && ["", "--startup"].contains(&data.arguments.as_str()))
        {
            return Err("启动文件夹中已有同名的其他文件，已保留原文件".into());
        }
        Some((fs::read(path).map_err(|e| e.to_string())?, data))
    } else {
        None
    };
    let changed = if enabled {
        let matches = old.as_ref().is_some_and(|(_, v)| {
            same_path(&v.target, executable)
                && v.arguments == "--startup"
                && v.description == MARKER
                && executable
                    .parent()
                    .is_some_and(|p| same_path(&v.directory, p))
        });
        if !matches {
            fs::create_dir_all(path.parent().ok_or("找不到启动文件夹")?)
                .map_err(|e| e.to_string())?;
            atomic_link(path, executable)?;
        }
        !matches
    } else if old.is_some() {
        fs::remove_file(path).map_err(|e| e.to_string())?;
        true
    } else {
        false
    };
    if let Err(error) = cleanup() {
        if changed {
            let restore = if let Some((bytes, _)) = &old {
                fs::write(path, bytes)
            } else {
                fs::remove_file(path)
            };
            if let Err(e) = restore {
                return Err(format!("{error}；{e}"));
            }
        }
        return Err(error);
    }
    Ok(())
}
fn read_command(key: &Key, name: &str) -> Result<Option<String>, String> {
    let name = HSTRING::from(name);
    let mut kind = REG_SZ;
    let mut bytes = 0;
    let status =
        unsafe { RegQueryValueExW(key.0, &name, None, Some(&mut kind), None, Some(&mut bytes)) };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    status.ok().map_err(|e| e.to_string())?;
    if kind != REG_SZ || bytes > 65536 || bytes < 2 {
        return Ok(None);
    }
    let mut value = vec![0u16; (bytes as usize + 1) / 2];
    unsafe {
        RegQueryValueExW(
            key.0,
            &name,
            None,
            Some(&mut kind),
            Some(value.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    }
    .ok()
    .map_err(|e| e.to_string())?;
    Ok((kind == REG_SZ).then(|| decode(&value)))
}
fn open_run(root: HKEY, write: bool) -> Result<Option<Key>, String> {
    let mut key = HKEY::default();
    let access = KEY_QUERY_VALUE
        | if write {
            KEY_SET_VALUE
        } else {
            Default::default()
        };
    let status = unsafe { RegOpenKeyExW(root, &HSTRING::from(RUN), None, access, &mut key) };
    if status == ERROR_FILE_NOT_FOUND || status == ERROR_PATH_NOT_FOUND {
        return Ok(None);
    }
    if write && root == HKEY_LOCAL_MACHINE && status == ERROR_ACCESS_DENIED {
        return Err("旧版系统级自启动项需要管理员权限才能移除".into());
    }
    status.ok().map_err(|e| e.to_string())?;
    Ok(Some(Key(key)))
}
fn remove_legacy(executable: &Path, app_name: &str) -> Result<(), String> {
    // Read only these historical names. Never enumerate, create, or set Run values.
    let mut names = vec![app_name, "研译", "paperbridge-ui", "PaperBridge"];
    let mut seen = std::collections::HashSet::new();
    names.retain(|n| seen.insert(n.to_lowercase()));
    let mut owned = Vec::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Some(key) = open_run(root, false)? else {
            continue;
        };
        for name in &names {
            if !read_command(&key, name)?.is_some_and(|v| legacy_owned(&v, executable)) {
                continue;
            }
            // Check write permission for every owned entry before deleting any.
            let Some(writable) = open_run(root, true)? else {
                continue;
            };
            if read_command(&writable, name)?.is_some_and(|v| legacy_owned(&v, executable)) {
                owned.push((writable, *name));
            }
        }
    }
    for (key, name) in owned {
        // Re-check the command on the opened handle in case another process changed it.
        if !read_command(&key, name)?.is_some_and(|v| legacy_owned(&v, executable)) {
            continue;
        }
        let status = unsafe { RegDeleteValueW(key.0, &HSTRING::from(name)) };
        if status != ERROR_FILE_NOT_FOUND {
            status.ok().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
pub fn set(enabled: bool, app_name: String) -> Result<(), String> {
    // A fresh STA thread avoids borrowing an apartment initialized by another runtime.
    std::thread::spawn(move || {
        let _apartment = Apartment::new()?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        sync_link(&startup_folder()?.join(LINK_NAME), &exe, enabled, || {
            remove_legacy(&exe, &app_name)
        })
    })
    .join()
    .map_err(|_| "更新启动设置失败".to_owned())?
    .map_err(|e| format!("更新启动设置失败：{e}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn isolated(test: impl FnOnce(&Path) + Send + 'static) {
        std::thread::spawn(move || {
            let _com = Apartment::new().unwrap();
            let dir = std::env::temp_dir().join(format!("paperbridge-startup-{}", crate::id()));
            fs::create_dir(&dir).unwrap();
            test(&dir);
            for f in fs::read_dir(&dir).unwrap() {
                fs::remove_file(f.unwrap().path()).unwrap();
            }
            fs::remove_dir(&dir).unwrap();
        })
        .join()
        .unwrap();
    }
    #[test]
    fn shortcut_roundtrip_is_unicode_safe_idempotent_and_removes_only_its_own_link() {
        isolated(|dir| {
            let exe = dir.join("研译 model space.exe");
            fs::write(&exe, b"fixture").unwrap();
            let link = dir.join(LINK_NAME);
            let sentinel = dir.join("Other.lnk");
            fs::write(&sentinel, b"untouched").unwrap();
            sync_link(&link, &exe, true, || Ok(())).unwrap();
            let data = read_link(&link).unwrap();
            assert!(same_path(&data.target, &exe));
            assert!(same_path(&data.directory, dir));
            assert_eq!(data.arguments, "--startup");
            assert_eq!(data.description, MARKER);
            let original = fs::read(&link).unwrap();
            sync_link(&link, &exe, true, || Ok(())).unwrap();
            assert_eq!(fs::read(&link).unwrap(), original);
            let moved = dir.join("PaperBridge moved.exe");
            fs::write(&moved, b"fixture").unwrap();
            sync_link(&link, &moved, true, || Ok(())).unwrap();
            assert!(same_path(&read_link(&link).unwrap().target, &moved));
            sync_link(&link, &exe, false, || Ok(())).unwrap();
            sync_link(&link, &exe, false, || Ok(())).unwrap();
            assert!(!link.exists());
            assert_eq!(fs::read(&sentinel).unwrap(), b"untouched");
        })
    }
    #[test]
    fn failures_preserve_other_files_and_restore_our_previous_shortcut() {
        isolated(|dir| {
            let exe = dir.join("PaperBridge.exe");
            fs::write(&exe, b"fixture").unwrap();
            let link = dir.join(LINK_NAME);
            fs::write(&link, b"a different file").unwrap();
            assert!(sync_link(&link, &exe, true, || Ok(())).is_err());
            assert!(sync_link(&link, &exe, false, || Ok(())).is_err());
            assert_eq!(fs::read(&link).unwrap(), b"a different file");
            fs::remove_file(&link).unwrap();
            sync_link(&link, &exe, true, || Ok(())).unwrap();
            let original = fs::read(&link).unwrap();
            assert!(
                sync_link(&link, &exe, false, || Err("fixture cleanup failure".into())).is_err()
            );
            assert_eq!(fs::read(&link).unwrap(), original);
            sync_link(&link, &exe, false, || Ok(())).unwrap();
            assert!(
                sync_link(&link, &exe, true, || Err("fixture cleanup failure".into())).is_err()
            );
            assert!(!link.exists());
        })
    }
    #[test]
    fn legacy_migration_matches_only_our_exact_executables_and_startup_argument() {
        let exe = Path::new(r"C:\Apps\PaperBridge\PaperBridge-style-preview.exe");
        for command in [
            r#"C:\Apps\PaperBridge\PaperBridge.exe --startup"#,
            r#""C:\Apps\PaperBridge\PaperBridge.exe" --startup"#,
            r#"c:\apps\paperbridge\PaperBridge-style-preview.exe --startup"#,
        ] {
            assert!(legacy_owned(command, exe), "{command}");
        }
        for command in [
            r"C:\Other\PaperBridge.exe --startup",
            r"C:\Apps\PaperBridge\Different.exe --startup",
            r"C:\Apps\PaperBridge\PaperBridge.exe --other",
            r"C:\Apps\PaperBridge\PaperBridge.exe --startup --extra",
            r"C:\Apps\PaperBridge\PaperBridge.exe",
        ] {
            assert!(!legacy_owned(command, exe), "{command}");
        }
    }
}
