//! Optional Transformers backend, separate from RapidOCR and its frozen runtime.
use crate::system::DesktopCommandExt;
use serde_json::{json, Value};
use std::{fs, path::PathBuf, process::{Command, Stdio}, sync::Mutex};

pub const ENGINE: &str = "PaddleOCR-VL-1.8";
#[tauri::command]
pub async fn paddleocr_options()->Result<Value,String> {
    tauri::async_runtime::spawn_blocking(status).await.map_err(|e|e.to_string())?
}
const FILES: &[(&str, &str)] = &[
    ("paddleocr_vl.py", include_str!("../../engine/paddleocr_vl.py")),
    ("paddleocr-vl-model.json", include_str!("../../engine/paddleocr-vl-model.json")),
    ("downloads.py", include_str!("../../engine/downloads.py")),
    ("parallel_download.py", include_str!("../../engine/parallel_download.py")),
    ("task_control.py", include_str!("../../engine/task_control.py")),
    ("install_progress.py", include_str!("../../engine/install_progress.py")),
];
static DEPLOY: Mutex<()> = Mutex::new(());
static RUN: Mutex<()> = Mutex::new(());
pub fn catalog() -> Value { serde_json::from_str(include_str!("../../engine/paddleocr-vl-gguf.json")).expect("pinned PaddleOCR GGUF catalog") }
pub fn model_valid(id:&str)->bool { id=="bf16" || catalog()["models"].as_array().unwrap().iter().any(|m|m["id"]==id) }
pub fn profile()->Result<Value,String> {
    let c=crate::config::read()?;
    profile_from(&c)
}
fn profile_from(c:&Value)->Result<Value,String> {
    let id=c["paddleocr_vl_model_id"].as_str().unwrap_or("bf16");
    let raw=c["paddleocr_vl_device"].as_str().unwrap_or("cpu");
    let device=if id.starts_with("gguf-")&&raw=="cuda" {"Vulkan0"} else if id=="bf16"&&raw.starts_with("Vulkan") {"cuda"} else {raw};
    Ok(json!({"paddleocr_vl_model_id":id,"paddleocr_vl_device":device,"paddleocr_vl_cpu_threads":c["paddleocr_vl_cpu_threads"].as_u64().unwrap_or(0)}))
}
pub fn effective()->Result<Value,String> { Ok(crate::model_lifecycle::active_selection("paddleocr").unwrap_or(profile()?)) }
pub fn gguf_path(file:&str)->Result<PathBuf,String> { Ok(crate::root()?.join("models/paddleocr-vl/gguf").join(file)) }
pub fn file_ready(file:&Value)->bool {
    use std::io::Read;
    file["file"].as_str().is_some_and(|name|gguf_path(name).is_ok_and(|path| {
        if !path.metadata().is_ok_and(|m|Some(m.len())==file["size"].as_u64()) {return false;}
        if !name.ends_with(".gguf") {return true;}
        let mut magic=[0;4];std::fs::File::open(path).and_then(|mut f|f.read_exact(&mut magic)).is_ok()&&magic==*b"GGUF"
    }))
}
pub fn model(id:&str)->Result<Value,String> { catalog()["models"].as_array().unwrap().iter().find(|m|m["id"]==id).cloned().ok_or("PaddleOCR-VL 模型无效".into()) }
pub fn model_ready(id:&str)->bool { model(id).is_ok_and(|m|file_ready(&m)&&file_ready(&catalog()["projector"])&&file_ready(&catalog()["template"])) }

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
    Ok(profile()?["paddleocr_vl_device"].as_str().unwrap_or("cpu").to_owned())
}
pub fn run(request:Value)->Result<Value,String> {
    let _guard=RUN.lock().map_err(|_|"模型运行时正在使用中")?;
    let selected=effective()?;
    let id=selected["paddleocr_vl_model_id"].as_str().unwrap_or("bf16");
    if id.starts_with("gguf-") {
        let usage=if request["action"]=="ocr" {Some(crate::model_lifecycle::begin_use("paddleocr",request["session"].as_str())?)} else {None};
        let ticket=request["load_epoch"].as_u64().or_else(||usage.as_ref().map(|u|u.ticket())).unwrap_or_else(||crate::model_lifecycle::epoch("paddleocr"));
        let _activity=crate::model_lifecycle::Activity{key:"paddleocr",ticket,phase:1};
        let result=crate::paddleocr_gguf::run(&selected,request["path"].as_str(),ticket);
        crate::model_lifecycle::finish("paddleocr",ticket,result.is_ok());
        if result.is_err() && crate::model_lifecycle::valid("paddleocr",ticket) {crate::model_lifecycle::cancel("paddleocr");}
        result
    } else {
        let ticket=request["load_epoch"].as_u64().unwrap_or_else(||crate::model_lifecycle::epoch("paddleocr"));
        crate::model_lifecycle::set_profile("paddleocr",ticket,selected)?;
        crate::inference::runtime("paddleocr",request)
    }
}
fn managed_python(device: &str) -> Result<PathBuf, String> {
    Ok(crate::root()?.join(format!("engines/paddleocr-vl/{device}/python/python.exe")))
}
fn missing_engine(model_id: &str, device: &str) -> &'static str {
    match (model_id.starts_with("gguf-"), device == "cpu") {
        (false, true) => "尚未安装 BF16 · CPU 引擎，请安装“CPU 推理引擎 · Safetensors”。",
        (false, false) => "当前选择 GPU（CUDA），但尚未安装 BF16 · GPU 引擎；请安装“GPU 推理引擎 · Safetensors”，或将运行设备切换为 CPU。",
        (true, true) => "尚未安装 GGUF · CPU 引擎，请安装“CPU 推理引擎 · GGUF”。",
        (true, false) => "尚未安装 GGUF · GPU 引擎，请安装“GPU 推理引擎 · GGUF”，或将运行设备切换为 CPU。",
    }
}
pub fn check_engine() -> Result<Value, String> {
    let config = crate::config::read()?;
    let selected = profile_from(&config)?;
    let id = selected["paddleocr_vl_model_id"].as_str().unwrap_or("bf16");
    let device = selected["paddleocr_vl_device"].as_str().unwrap_or("cpu");
    if id.starts_with("gguf-") {
        return if crate::hymt_models::engine_installed_for("paddleocr", device != "cpu") {
            Ok(json!({"version":"llama.cpp · b9048"}))
        } else { Err(missing_engine(id, device).into()) };
    }
    let executable = config["paddleocr_vl_python_path"].as_str().filter(|s| !s.is_empty())
        .map(PathBuf::from).filter(|p|p.is_file()).unwrap_or(managed_python(device)?);
    if !executable.is_file() { return Err(missing_engine(id, device).into()); }
    let mut result = crate::inference::runtime("paddleocr-setup", json!({"action":"check","executable":executable,"device":device}))?;
    result["version"] = json!(format!("Transformers · {}", result["transformers"].as_str().unwrap_or("5.25.0")));
    Ok(result)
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
    let device = device()?;
    let selected = managed_python(&device)?;
    if !bootstrap && selected.is_file() { return Ok(selected); }
    if !bootstrap { return Err(missing_engine("bf16", &device).into()); }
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
    let mut models=vec![json!({"id":"bf16","name":"PaddleOCR-VL-1.8 · BF16","format":"Safetensors","size":manifest["files"].as_array().unwrap().iter().filter_map(|f|f["size"].as_u64()).sum::<u64>(),"installed":model,"available":true})];
    for mut entry in catalog()["models"].as_array().unwrap().clone() {
        entry["format"]=json!("GGUF");entry["installed"]=json!(model_ready(entry["id"].as_str().unwrap()));entry["available"]=json!(true);
        entry["size"]=json!(entry["size"].as_u64().unwrap()+catalog()["projector"]["size"].as_u64().unwrap());
        models.push(entry);
    }
    let selected=profile()?;
    let gguf=selected["paddleocr_vl_model_id"].as_str().unwrap_or("bf16").starts_with("gguf-");
    let cuda_devices=crate::local_devices::cuda_devices();
    let mut devices=if gguf {crate::hymt_models::devices_for("paddleocr")} else {cuda_devices.clone()};
    if gguf && !devices.iter().any(|d|d["id"]!="cpu") { devices.push(json!({"id":"Vulkan0","name":"Vulkan"})); }
    Ok(json!({"engine":"paddleocr","models":models,"devices":devices,"cuda_devices":cuda_devices,"selected_model":selected["paddleocr_vl_model_id"],"selected_device":selected["paddleocr_vl_device"],"cpu_threads":selected["paddleocr_vl_cpu_threads"],"active":crate::model_lifecycle::active_selection("paddleocr"),
        "gguf_cpu_installed":crate::hymt_models::engine_installed_for("paddleocr",false),"gguf_gpu_installed":crate::hymt_models::engine_installed_for("paddleocr",true),
        "paddleocr_cpu":ready("cpu"),"paddleocr_cuda":ready("cuda"),"paddleocr_external":external,
        "paddleocr_device":device()?,"paddleocr_model":model,"paddleocr":if gguf {crate::hymt_models::engine_installed_for("paddleocr",selected["paddleocr_vl_device"]!="cpu")}else{external || ready(&device()?)},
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
    if ["gguf_cpu","gguf_gpu"].contains(&component) {
        if !cfg!(all(windows,target_arch="x86_64")) {return Err("此平台请手动安装匹配的 llama.cpp 引擎".into());}
        let gpu=component=="gguf_gpu";
        let (archive,sha)=crate::hymt_models::engine_release(gpu);
        let path=crate::root()?.join("data/downloads").join(archive);
        crate::inference::runtime("installer",json!({"action":"download_file","url":format!("https://github.com/ggml-org/llama.cpp/releases/download/b9048/{archive}"),"path":path,"sha256":sha}))?;
        let _guard=RUN.lock().map_err(|_|"模型运行时正在使用中")?;
        if crate::model_lifecycle::active_selection("paddleocr").is_some_and(|a|a["paddleocr_vl_model_id"].as_str().is_some_and(|s|s.starts_with("gguf-"))&&(a["paddleocr_vl_device"]!="cpu")==gpu) {crate::model_lifecycle::cancel("paddleocr");}
        crate::inference::runtime("installer",json!({"action":"extract_runtime","archive":path,"destination":crate::hymt_models::engine_folder_for("paddleocr",gpu)?}))?;
    } else if component.starts_with("gguf-") {
        let model=model(component)?;let catalog=catalog();
        for file in [&catalog["projector"],&catalog["template"],&model] {
            crate::inference::runtime("installer",json!({"action":"download_file","url":format!("https://huggingface.co/{}/resolve/{}/{}",file["repository"].as_str().or(catalog["repository"].as_str()).unwrap(),file["revision"].as_str().or(catalog["revision"].as_str()).unwrap(),file["remote_file"].as_str().or(file["file"].as_str()).unwrap()),"path":gguf_path(file["file"].as_str().unwrap())?,"sha256":file["sha256"]}))?;
        }
        crate::config::atomic(&crate::root()?.join("models/paddleocr-vl/gguf/sources.json"),&catalog)?;
    } else
    if ["cpu", "cuda"].contains(&component) {
        if !cfg!(all(windows, target_arch="x86_64")) { return Err("此平台请安装 Transformers 5.25.0 和 PyTorch，然后选择已有 Python 程序".into()); }
        crate::inference::restart_runtime("paddleocr-setup");
        let result = crate::inference::runtime("paddleocr-setup", json!({"action":"install_environment","device":component}));
        crate::inference::restart_runtime("paddleocr-setup");
        result?;
        // Pending configuration changes do not stop an already loaded model.
        crate::config::save(json!({"paddleocr_vl_python_path":""}))?;
    } else if ["model","bf16"].contains(&component) {
        crate::inference::runtime("paddleocr-setup", json!({"action":"install_model"}))?;
        crate::inference::restart_runtime("paddleocr-setup");
    } else { return Err("PaddleOCR-VL 组件无效".into()); }
    Ok(())
}
pub fn remove_model(id:&str) -> Result<(), String> {
    let _guard=RUN.lock().map_err(|_|"模型运行时正在使用中")?;
    if crate::model_lifecycle::active_selection("paddleocr").is_some_and(|a|a["paddleocr_vl_model_id"]==id || (id=="model"&&a["paddleocr_vl_model_id"]=="bf16")) {crate::model_lifecycle::cancel("paddleocr");}
    if id.starts_with("gguf-") {
        let model=model(id)?;
        let path=gguf_path(model["file"].as_str().unwrap())?;
        if path.exists() {
            if !path.canonicalize().map_err(|e|e.to_string())?.starts_with(crate::root()?.canonicalize().map_err(|e|e.to_string())?) {return Err("模型路径不在当前程序目录，已取消删除".into());}
            fs::remove_file(path).map_err(|e|e.to_string())?;
        }
        return Ok(());
    }
    if !["model","bf16"].contains(&id) {return Err("PaddleOCR-VL 模型无效".into());}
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
    fn missing_engine_distinguishes_model_format_and_selected_device() {
        assert!(missing_engine("bf16", "cuda").contains("BF16 · GPU"));
        assert!(missing_engine("bf16", "cuda").contains("切换为 CPU"));
        assert!(missing_engine("bf16", "cpu").contains("BF16 · CPU"));
        assert!(missing_engine("gguf-q4_k_m", "cpu").contains("GGUF · CPU"));
        assert!(missing_engine("gguf-q4_k_m", "Vulkan0").contains("GGUF · GPU"));
    }
    #[test]
    fn quantized_catalog_has_unique_safe_pinned_files() {
        let data=catalog();let mut ids=std::collections::HashSet::new();
        assert_eq!(data["revision"].as_str().unwrap().len(),40);
        assert_eq!(data["models"].as_array().unwrap().len(),18);
        assert_eq!(data["template"]["revision"].as_str().unwrap().len(),40);
        assert_eq!(data["template"]["sha256"].as_str().unwrap().len(),64);
        assert_eq!(data["template"]["repository"],"PaddlePaddle/PaddleOCR-VL-1.8-GGUF");
        for entry in data["models"].as_array().unwrap().iter().chain(std::iter::once(&data["projector"])) {
            let name=entry["file"].as_str().unwrap();assert!(!name.contains('/')&&!name.contains('\\'));assert!(name.ends_with(".gguf"));
            assert_eq!(entry["sha256"].as_str().unwrap().len(),64);assert!(entry["size"].as_u64().unwrap()>0);
            if let Some(id)=entry["id"].as_str() {assert!(ids.insert(id));assert!(model_valid(id));}
        }
        for quant in ["gguf-q3_k_m","gguf-q4_k_m","gguf-q5_k_m","gguf-q6_k","gguf-q8_0"] {assert!(model_valid(quant));}
        assert!(!model_valid("../../unsafe"));
    }
    #[cfg(windows)]
    #[test]
    #[ignore="Requires isolated GGUF fixture with pinned model files; no automatic downloads"]
    fn resident_gguf_recognizes_fixture_and_releases_on_close() {
        let root=crate::root().unwrap();assert!(root.join("paddle-gguf-probe-root").is_file());
        let config=crate::config::read().unwrap();assert_eq!(config["paddleocr_vl_model_id"],"gguf-q4_k_m");
        crate::model_lifecycle::session_opened("paddle-gguf-fixture");
        let result=run(json!({"action":"ocr","path":root.join("fixture.png"),"session":"paddle-gguf-fixture"})).unwrap();
        assert!(result["text"].as_str().unwrap().contains("PaperBridge"),"{result}");
        assert_eq!(crate::model_lifecycle::snapshot()["paddleocr"],"loaded");
        crate::config::save(json!({"paddleocr_vl_model_id":"bf16","paddleocr_vl_device":"cuda"})).unwrap();
        let again=run(json!({"action":"ocr","path":root.join("fixture.png"),"session":"paddle-gguf-fixture"})).unwrap();
        assert!(again["text"].as_str().unwrap().contains("PaperBridge"));
        assert_eq!(effective().unwrap()["paddleocr_vl_model_id"],"gguf-q4_k_m");
        crate::model_lifecycle::session_closed("paddle-gguf-fixture");
        crate::inference::release_automatic_models();
        assert_eq!(crate::model_lifecycle::snapshot()["paddleocr"],"unloaded");
        assert_eq!(effective().unwrap()["paddleocr_vl_model_id"],"bf16");
    }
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
