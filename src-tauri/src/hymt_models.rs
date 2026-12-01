//! Pinned official GGUF catalogue and explicit llama.cpp device selection.
use crate::system::DesktopCommandExt;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    process::{Command, Stdio},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
pub const DEFAULT_MODEL: &str = "1.8b-q4_k_m";
static MODELS: LazyLock<Vec<Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("hymt_catalog.json")).unwrap());
static DEVICES: Mutex<Option<(Instant, bool, Vec<Value>)>> = Mutex::new(None);
pub fn models() -> &'static [Value] {
    &MODELS
}
pub fn model(id: &str) -> Result<&'static Value, String> {
    MODELS
        .iter()
        .find(|m| m["id"] == id)
        .ok_or("HY-MT 模型选项无效".into())
}
pub fn model_path(id: &str) -> Result<PathBuf, String> {
    Ok(crate::root()?
        .join("translators/hymt")
        .join(model(id)?["file"].as_str().unwrap()))
}
pub fn engine_folder(gpu: bool) -> Result<PathBuf, String> {
    let folder = crate::root()?.join("translators/hymt");
    Ok(if gpu {
        folder.join("engines/vulkan")
    } else {
        folder
    })
}
pub fn engine_installed(gpu: bool) -> bool {
    engine_folder(gpu).ok().is_some_and(|p| {
        ["llama-cli", "llama-server"]
            .iter()
            .all(|n| p.join(crate::system::executable(n)).is_file())
            && (!gpu
                || p.join(if cfg!(windows) {
                    "ggml-vulkan.dll"
                } else {
                    "libggml-vulkan.so"
                })
                .is_file())
    })
}
pub fn installed(id: &str) -> bool {
    use std::io::Read;
    let Ok(p) = model_path(id) else { return false };
    let mut magic = [0; 4];
    p.metadata()
        .is_ok_and(|m| m.len() == model(id).unwrap()["size"].as_u64().unwrap())
        && std::fs::File::open(p)
            .and_then(|mut f| f.read_exact(&mut magic))
            .is_ok()
        && magic == *b"GGUF"
}
pub fn device_id(value: &str) -> bool {
    value == "cpu"
        || value
            .strip_prefix("Vulkan")
            .is_some_and(|s| !s.is_empty() && s.len() < 4 && s.bytes().all(|b| b.is_ascii_digit()))
}
pub fn validate(c: &Value) -> Result<(), String> {
    model(c["hymt_model_id"].as_str().unwrap_or(DEFAULT_MODEL))?;
    if !device_id(c["hymt_device"].as_str().unwrap_or("cpu")) {
        return Err("HY-MT 运行设备无效".into());
    }
    if !c["hymt_cpu_threads"].as_u64().is_some_and(|n| n <= 256) {
        return Err("CPU 线程数应为 0–256，0 表示自动".into());
    }
    Ok(())
}
pub fn fingerprint(c: &Value) -> String {
    format!(
        "{}|{}|{}",
        c["hymt_model_id"].as_str().unwrap_or(DEFAULT_MODEL),
        c["hymt_device"].as_str().unwrap_or("cpu"),
        c["hymt_cpu_threads"].as_u64().unwrap_or(0)
    )
}
fn physical_memory() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        unsafe {
            GlobalMemoryStatusEx(&mut status).ok()?;
        }
        return Some((status.ullTotalPhys, status.ullAvailPhys));
    }
    #[cfg(not(windows))]
    {
        None
    }
}
fn cpu_budget_fits(bytes: u64, available: u64) -> bool {
    available
        >= bytes
            .saturating_add(bytes / 5)
            .saturating_add(2 * 1024 * 1024 * 1024)
}
pub fn check_cpu_memory(c: &Value) -> Result<(), String> {
    if c["hymt_device"].as_str().unwrap_or("cpu") != "cpu" {
        return Ok(());
    }
    let bytes = model(c["hymt_model_id"].as_str().unwrap_or(DEFAULT_MODEL))?["size"]
        .as_u64()
        .unwrap();
    if physical_memory().is_some_and(|(_, available)| !cpu_budget_fits(bytes, available)) {
        return Err("当前可用内存不足以在 CPU 加载所选模型，请选择 GPU 或更小的模型".into());
    }
    Ok(())
}
pub fn check_load_memory(c: &Value) -> Result<(), String> {
    if c["hymt_device"].as_str().unwrap_or("cpu") == "cpu" {
        return check_cpu_memory(c);
    }
    let bytes = model(c["hymt_model_id"].as_str().unwrap_or(DEFAULT_MODEL))?["size"]
        .as_u64()
        .unwrap();
    if let Ok(mut cache) = DEVICES.lock() {
        *cache = None;
    }
    let device = c["hymt_device"].as_str().unwrap_or("");
    if let Some(d) = devices().into_iter().find(|d| d["id"] == device) {
        if let Some(free) = d["name"]
            .as_str()
            .and_then(|s| s.split(" MiB free").next())
            .and_then(|s| s.split_whitespace().last())
            .and_then(|s| s.parse::<u64>().ok())
        {
            if bytes > free * 1024 * 1024 {
                return Err(
                    "所选 GPU 的可用显存小于模型权重，无法完整加载；请选择更小的量化模型".into(),
                );
            }
        }
    }
    Ok(())
}
pub fn startup_allowed(c: &Value) -> bool {
    if c["hymt_device"].as_str().unwrap_or("cpu") != "cpu" {
        return true;
    }
    let Ok(m) = model(c["hymt_model_id"].as_str().unwrap_or(DEFAULT_MODEL)) else {
        return false;
    };
    let bytes = m["size"].as_u64().unwrap();
    // Keep startup responsive on small-memory machines; explicit loads still check available RAM.
    physical_memory()
        .map(|(total, available)| bytes < total / 100 * 45 && cpu_budget_fits(bytes, available))
        .unwrap_or(bytes < 6 * 1024 * 1024 * 1024)
}
pub struct RunSpec {
    pub model: PathBuf,
    pub folder: PathBuf,
    pub args: Vec<String>,
    pub fingerprint: String,
}
pub fn run_spec(c: &Value) -> Result<RunSpec, String> {
    validate(c)?;
    let id = c["hymt_model_id"].as_str().unwrap_or(DEFAULT_MODEL);
    let device = c["hymt_device"].as_str().unwrap_or("cpu");
    let gpu = device != "cpu";
    if !installed(id) {
        return Err("所选 HY-MT 模型未安装，请在模型管理中安装".into());
    }
    if !engine_installed(gpu) {
        return Err(if gpu {
            "请先安装 HY-MT GPU 引擎"
        } else {
            "请先安装 HY-MT CPU 引擎"
        }
        .into());
    }
    if gpu && !devices().iter().any(|d| d["id"] == device) {
        return Err("所选 GPU 未检测到，请重新选择运行设备".into());
    }
    Ok(RunSpec {
        model: model_path(id)?,
        folder: engine_folder(gpu)?,
        args: execution_args(device, c["hymt_cpu_threads"].as_u64().unwrap_or(0)),
        fingerprint: fingerprint(c),
    })
}
fn default_threads(device: &str, logical: u64) -> u64 {
    // The automatic setting leaves CPU capacity for input, drawing and other apps.
    (logical / 2)
        .max(1)
        .min(if device == "cpu" { 4 } else { 2 })
}
fn execution_args(device: &str, threads: u64) -> Vec<String> {
    let mut a = if device == "cpu" {
        vec!["--device", "none", "-ngl", "0"]
    } else {
        vec!["--device", device, "-ngl", "99", "--split-mode", "none"]
    }
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();
    let threads = if threads > 0 {
        threads
    } else {
        default_threads(
            device,
            std::thread::available_parallelism()
                .map(|n| n.get() as u64)
                .unwrap_or(1),
        )
    };
    a.extend([
        "-t".into(),
        threads.to_string(),
        "-tb".into(),
        threads.to_string(),
        "--prio".into(),
        "-1".into(),
    ]);
    a
}
fn parse_devices(text: &str) -> Vec<Value> {
    text.lines()
        .filter_map(|line| {
            let (id, name) = line.trim().split_once(':')?;
            let id = id.trim();
            device_id(id)
                .then(|| json!({"id":id,"name":name.trim()}))
                .filter(|_| id != "cpu")
        })
        .collect()
}
pub fn devices() -> Vec<Value> {
    let ready = engine_installed(true);
    if let Ok(cache) = DEVICES.lock() {
        if let Some((at, old, values)) = cache.as_ref() {
            if *old == ready && at.elapsed() < Duration::from_secs(300) {
                return values.clone();
            }
        }
    }
    let mut values = vec![
        json!({"id":"cpu","name":"CPU","logical_processors":std::thread::available_parallelism().map(|n|n.get()).unwrap_or(1)}),
    ];
    if ready {
        if let Ok(folder) = engine_folder(true) {
            if let Ok(mut child) = Command::new(folder.join(crate::system::executable("llama-cli")))
                .arg("--list-devices")
                .current_dir(&folder)
                .background()
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                let until = Instant::now() + Duration::from_secs(6);
                loop {
                    if child.try_wait().ok().flatten().is_some() {
                        if let Ok(out) = child.wait_with_output() {
                            values.extend(parse_devices(&String::from_utf8_lossy(&out.stdout)));
                        }
                        break;
                    }
                    if Instant::now() >= until {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(30));
                }
            }
        }
    }
    if let Ok(mut c) = DEVICES.lock() {
        *c = Some((Instant::now(), ready, values.clone()));
    }
    values
}
pub fn inventory() -> Result<Value, String> {
    let c = crate::config::read()?;
    let entries = models()
        .iter()
        .map(|m| {
            let mut v = m.clone();
            v["installed"] = json!(installed(m["id"].as_str().unwrap()));
            v
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"models":entries,"cpu_installed":engine_installed(false),"gpu_installed":engine_installed(true),"devices":devices(),"selected_model":c["hymt_model_id"].as_str().unwrap_or(DEFAULT_MODEL),"selected_device":c["hymt_device"].as_str().unwrap_or("cpu"),"cpu_threads":c["hymt_cpu_threads"].as_u64().unwrap_or(0),"active":crate::model_lifecycle::active_selection("hymt")}),
    )
}
#[tauri::command]
pub async fn hymt_options() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(inventory)
        .await
        .map_err(|e| e.to_string())?
}
pub fn engine_release(gpu: bool) -> (&'static str, &'static str) {
    if gpu {
        (
            "llama-b9048-bin-win-vulkan-x64.zip",
            "b82f970ef95c99391467f86d91fccf05f82b842d7e7e2ad7d912c3b3cde8ee74",
        )
    } else {
        (
            "llama-b9048-bin-win-cpu-x64.zip",
            "7412d3b73de94b9d29d3a7f9f971c68f35bac3cc47c1a45fc60b01b962663938",
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn official_quantizations_are_pinned_and_unique() {
        let mut seen = std::collections::HashSet::new();
        assert_eq!(models().len(), 6);
        for m in models() {
            assert!(seen.insert(m["id"].as_str().unwrap()));
            assert_eq!(m["sha256"].as_str().unwrap().len(), 64);
            assert_eq!(m["revision"].as_str().unwrap().len(), 40);
            assert!(m["repo"].as_str().unwrap().starts_with("tencent/"));
        }
        assert!(model("../outside.gguf").is_err());
    }
    #[test]
    fn cpu_explicitly_disables_gpu_and_gpu_selects_one_device() {
        assert_eq!(
            &execution_args("cpu", 0)[..4],
            ["--device", "none", "-ngl", "0"]
        );
        assert_eq!(default_threads("Vulkan0", 16), 2);
        assert_eq!(default_threads("cpu", 16), 4);
        assert_eq!(default_threads("cpu", 1), 1);
        let gpu = execution_args("Vulkan1", 8);
        assert!(gpu.windows(2).any(|w| w == ["--device", "Vulkan1"]));
        assert!(gpu.windows(2).any(|w| w == ["-t", "8"]));
        assert!(!device_id("Vulkan0,CUDA1"));
        assert!(!device_id("../GPU"));
        let d = parse_devices(
            "Available devices:\n  Vulkan0: NVIDIA RTX (8192 MiB)\n  Vulkan1: Intel GPU\nnoise",
        );
        assert_eq!(d.len(), 2);
    }
    #[test]
    fn different_quantizations_do_not_share_translation_cache() {
        let mut c = crate::config::defaults();
        let key = fingerprint(&c);
        c["hymt_model_id"] = json!("7b-q8_0");
        assert_ne!(key, fingerprint(&c));
    }
    #[test]
    fn cpu_budget_keeps_space_for_context_and_other_apps() {
        assert!(!cpu_budget_fits(7981929344, 8 * 1024 * 1024 * 1024));
        assert!(cpu_budget_fits(1133080512, 6 * 1024 * 1024 * 1024));
    }
}
