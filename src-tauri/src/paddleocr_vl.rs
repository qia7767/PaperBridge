//! Optional Transformers backend, separate from RapidOCR and its frozen runtime.
use crate::system::DesktopCommandExt;
use serde_json::{json, Value};
use std::{fs, path::PathBuf, process::{Command, Stdio}, sync::Mutex};

pub const ENGINE: &str = "PaddleOCR-VL-1.8";
const FILES: &[(&str, &str)] = &[
    ("paddleocr_vl.py", include_str!("../../engine/paddleocr_vl.py")),
    ("paddleocr-vl-model.json", include_str!("../../engine/paddleocr-vl-model.json")),
    ("downloads.py", include_str!("../../engine/downloads.py")),
    ("parallel_download.py", include_str!("../../engine/parallel_download.py")),
    ("task_control.py", include_str!("../../engine/task_control.py")),
    ("install_progress.py", include_str!("../../engine/install_progress.py")),
];
static DEPLOY: Mutex<()> = Mutex::new(());

pub fn script() -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    let _lock = DEPLOY.lock().map_err(|_| "运行时正在准备")?;
    let mut hash = Sha256::new();
    for (name, body) in FILES { hash.update(name); hash.update(body); }
    let folder = crate::root()?.join("data/optional-runtimes").join(format!("paddleocr-vl-{:x}", hash.finalize()));
    if !folder.join(".ready").is_file() {
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        for (name, body) in FILES { fs::write(folder.join(name), body).map_err(|e| e.to_string())?; }
        fs::write(folder.join(".ready"), b"1").map_err(|e| e.to_string())?;
    }
    Ok(folder.join("paddleocr_vl.py"))
}

pub fn device() -> Result<String, String> {
    Ok(crate::config::read()?["paddleocr_vl_device"].as_str().unwrap_or("cpu").to_owned())
}
fn managed_python(device: &str) -> Result<PathBuf, String> {
    Ok(crate::root()?.join(format!("engines/paddleocr-vl/{device}/python/python.exe")))
}
pub fn python(bootstrap: bool) -> Result<PathBuf, String> {
    let config = crate::config::read()?;
    if bootstrap {
        let path=crate::root()?.join("engines/paddleocr-vl/bootstrap/python/python.exe");
        if path.is_file() { return Ok(path); }
    }
    if let Some(path) = config["paddleocr_vl_python_path"].as_str().filter(|s| !s.is_empty()).map(PathBuf::from).filter(|p|p.is_file()) {
        return Ok(path);
    }
    let selected = managed_python(&device()?)?;
    if !bootstrap && selected.is_file() { return Ok(selected); }
    if !bootstrap { return Err("请先在模型管理中安装 PaddleOCR-VL 引擎或选择已有 Python 程序".into()); }
    // Only installation probes interpreters. Inventory reads never import torch.
    let easy = crate::system::easy_python()?;
    let candidates = [(easy.to_string_lossy().into_owned(), Vec::<&str>::new()), ("py".into(),vec!["-3.12"]), ("python".into(), vec![]), ("python3".into(), vec![])];
    for (program, args) in candidates {
        if let Ok(output) = Command::new(program).args(args).args(["-I", "-c", "import sys;assert sys.version_info>=(3,11);print(sys.executable)"])
            .background().stdin(Stdio::null()).output() {
            if output.status.success() {
                let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
                if path.is_file() { return Ok(path); }
            }
        }
    }
    Err("请先安装 Python 3.11 或更新版本，或在模型管理中选择已有 Python 程序".into())
}
pub fn status() -> Result<Value, String> {
    let root = crate::root()?;
    let config = crate::config::read()?;
    let external = config["paddleocr_vl_python_path"].as_str().is_some_and(|s| !s.is_empty() && std::path::Path::new(s).is_file());
    let ready = |device: &str| root.join(format!("engines/paddleocr-vl/{device}/.ready.json")).is_file()
        && managed_python(device).is_ok_and(|p| p.is_file());
    let manifest: Value = serde_json::from_str(FILES[1].1).map_err(|e|e.to_string())?;
    let folder = root.join("models/paddleocr-vl/PaddleOCR-VL-1.8");
    let marker = fs::read(folder.join(".ready.json")).ok().and_then(|bytes|serde_json::from_slice::<Value>(&bytes).ok());
    let model = marker.is_some_and(|v|v["revision"] == manifest["revision"])
        && manifest["files"].as_array().is_some_and(|files| files.iter().all(|f| f["name"].as_str().is_some_and(|n| folder.join(n).metadata().is_ok_and(|m|Some(m.len())==f["size"].as_u64()))));
    Ok(json!({"paddleocr_cpu":ready("cpu"),"paddleocr_cuda":ready("cuda"),"paddleocr_external":external,
        "paddleocr_device":device()?,"paddleocr_model":model,"paddleocr":external || ready(&device()?),
        "paddleocr_size":manifest["files"].as_array().unwrap().iter().filter_map(|f|f["size"].as_u64()).sum::<u64>()}))
}
pub fn select_python(path: &std::path::Path) -> Result<(), String> {
    if cfg!(windows) && !path.file_name().and_then(|n|n.to_str()).is_some_and(|n|n.eq_ignore_ascii_case("python.exe")) {
        return Err("请选择 Python 3.11 或更新版本的程序".into());
    }
    let output = Command::new(path).args(["-I","-c","import sys;assert sys.version_info>=(3,11)"]).background().stdin(Stdio::null()).output().map_err(|e|e.to_string())?;
    if !output.status.success() { return Err("请选择 Python 3.11 或更新版本的程序".into()); }
    crate::inference::restart_runtime("paddleocr");
    crate::inference::restart_runtime("paddleocr-setup");
    crate::config::save(json!({"paddleocr_vl_python_path":path}))?;
    Ok(())
}
pub fn install(component: &str) -> Result<(), String> {
    if ["cpu", "cuda"].contains(&component) {
        if !cfg!(all(windows, target_arch="x86_64")) { return Err("此平台请安装 Transformers 5.25.0 和 PyTorch，然后选择已有 Python 程序".into()); }
        crate::inference::restart_runtime("paddleocr-setup");
        let result = crate::inference::runtime("paddleocr-setup", json!({"action":"install_environment","device":component}));
        crate::inference::restart_runtime("paddleocr-setup");
        result?;
        // Pending configuration changes do not stop an already loaded model.
        crate::config::save(json!({"paddleocr_vl_device":component,"paddleocr_vl_python_path":""}))?;
    } else if component == "model" {
        crate::inference::runtime("paddleocr-setup", json!({"action":"install_model"}))?;
        crate::inference::restart_runtime("paddleocr-setup");
    } else { return Err("PaddleOCR-VL 组件无效".into()); }
    Ok(())
}
pub fn remove_model() -> Result<(), String> {
    crate::inference::restart_runtime("paddleocr");
    let folder = crate::root()?.join("models/paddleocr-vl/PaddleOCR-VL-1.8");
    if folder.exists() && !folder.canonicalize().map_err(|e|e.to_string())?.starts_with(crate::root()?.canonicalize().map_err(|e|e.to_string())?) {
        return Err("模型路径不在当前程序目录，已取消删除".into());
    }
    let manifest: Value = serde_json::from_str(FILES[1].1).map_err(|e|e.to_string())?;
    for name in std::iter::once(".ready.json").chain(manifest["files"].as_array().unwrap().iter().filter_map(|f|f["name"].as_str())) {
        let path = folder.join(name);
        if path.is_file() { fs::remove_file(path).map_err(|e|e.to_string())?; }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_manifest_is_pinned_and_contains_only_data() {
        let manifest:Value=serde_json::from_str(FILES[1].1).unwrap();
        assert_eq!(manifest["revision"].as_str().unwrap().len(),40);
        for file in manifest["files"].as_array().unwrap() {
            let name=file["name"].as_str().unwrap();
            assert!(!name.contains('/') && !name.contains('\\') && !name.ends_with(".py"));
            assert_eq!(file["sha256"].as_str().unwrap().len(),64);
            assert!(file["size"].as_u64().unwrap()>0);
        }
    }
}
