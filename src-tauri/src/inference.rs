use crate::system::DesktopCommandExt;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, LazyLock, Mutex,
    },
    time::Duration,
};
struct Runtime {
    child: Arc<Mutex<Child>>,
    input: ChildStdin,
    output: mpsc::Receiver<String>,
}
static RUNTIMES: LazyLock<Mutex<HashMap<String, Arc<Mutex<Option<Runtime>>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
fn spawn_runtime(kind: &str, ticket: u64) -> Result<Runtime, String> {
    let root = crate::root()?;
    let easy = kind == "easyocr";
    let paddle = ["paddleocr", "paddleocr-setup"].contains(&kind);
    let path = if paddle {
        crate::paddleocr_vl::python(kind == "paddleocr-setup")?
    } else if easy {
        crate::system::easy_python()?
    } else {
        crate::system::runtime_path()?
    };
    if !path.is_file() {
        return Err("模型运行时缺失，请恢复 runtime 目录".into());
    }
    let temp = root.join("data/temp");
    std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let mut command = Command::new(&path);
    if paddle { command.arg(crate::paddleocr_vl::script()?); command.env("PAPERBRIDGE_PADDLE_DEVICE",crate::paddleocr_vl::device()?); command.env("PAPERBRIDGE_PADDLE_THREADS",crate::config::read()?["paddleocr_vl_cpu_threads"].as_u64().unwrap_or(0).to_string()); }
    else if easy {
        command.arg(root.join("runtime/runtime.py"));
    }
    let mut child = command
        .arg("--root")
        .arg(&root)
        .arg("--kind")
        .arg(kind)
        .current_dir(path.parent().unwrap())
        .env("TEMP", &temp)
        .env("TMP", &temp)
        .env("PYTHONIOENCODING", "utf-8")
        .inference_background()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("无法启动模型运行时：{e}"))?;
    if let Err(e) = crate::system::track_child(&child) {
        let _ = child.kill();
        return Err(e);
    }
    let input = child.stdin.take().ok_or("无法连接模型运行时")?;
    let stdout = child.stdout.take().ok_or("无法读取模型运行时")?;
    let (tx, output) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let child = crate::model_lifecycle::track(kind, child, ticket)?;
    Ok(Runtime {
        child,
        input,
        output,
    })
}
pub fn runtime(kind: &str, mut request: Value) -> Result<Value, String> {
    if let Some(path) = crate::install_jobs::control_path() {
        request["control_path"] = json!(path);
    }
    request["download_threads"] = crate::install_jobs::thread_count()
        .map(|n| json!(n))
        .unwrap_or(crate::config::read()?["download_threads"].clone());
    let resident = ["argos", "ocr", "easyocr", "paddleocr"].contains(&kind)
        && ["warmup", "ocr", "argos_translate"].contains(&request["action"].as_str().unwrap_or(""))
        && (kind != "ocr" || request["engine"] == "RapidOCR" || request["action"] == "warmup");
    let _model_use = if resident && request["action"] != "warmup" {
        Some(crate::model_lifecycle::begin_use(kind, request["session"].as_str())?)
    } else { None };
    let ticket = request["load_epoch"].as_u64().or_else(|| _model_use.as_ref().map(|u| u.ticket()))
        .unwrap_or_else(|| crate::model_lifecycle::epoch(kind));
    let _activity = resident.then_some(crate::model_lifecycle::Activity { key: kind, ticket, phase: 1 });
    let handle = {
        let mut map = RUNTIMES.lock().map_err(|_| "运行时锁定")?;
        map.entry(kind.into())
            .or_insert_with(|| Arc::new(Mutex::new(None)))
            .clone()
    };
    let mut guard = handle.lock().map_err(|_| "模型运行时正在使用中")?;
    if !crate::model_lifecycle::valid(kind, ticket) {
        return Err("已取消加载".into());
    }
    if resident {
        crate::model_lifecycle::loading(kind, ticket)?;
    }
    if kind == "argos" && ARGOS_UPDATING.load(Ordering::Acquire) {
        return Err("Argos 模型正在更新，请稍后重试".into());
    }
    if guard
        .as_mut()
        .map(|r| {
            r.child
                .lock()
                .ok()
                .is_none_or(|mut c| c.try_wait().ok().flatten().is_some())
        })
        .unwrap_or(true)
    {
        *guard = Some(spawn_runtime(kind, ticket)?)
    }
    let r = guard.as_mut().unwrap();
    let body = serde_json::to_string(&request).map_err(|e| e.to_string())?;
    if writeln!(r.input, "{body}")
        .and_then(|_| r.input.flush())
        .is_err()
    {
        crate::model_lifecycle::stop(&r.child);
        if resident {
            crate::model_lifecycle::finish(kind, ticket, false);
        }
        *guard = None;
        return Err("模型进程已退出，请重试".into());
    }
    let deadline = std::time::Instant::now()
        + Duration::from_secs(if ["installer", "model-manager", "paddleocr-setup"].contains(&kind) {
            3600
        } else {
            600
        });
    loop {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        let line = match r.output.recv_timeout(remaining) {
            Ok(v) => v,
            Err(_) => {
                crate::model_lifecycle::stop(&r.child);
                if resident {
                    crate::model_lifecycle::finish(kind, ticket, false);
                }
                *guard = None;
                return Err("模型运行超时或进程退出，请重试；下载进度已保留".into());
            }
        };
        let v: Value = serde_json::from_str(&line).map_err(|_| "模型运行时响应格式无效")?;
        if v["event"] == "model-progress" {
            if let Some(path) = request["control_path"].as_str() {
                crate::install_jobs::progress(path, &v["data"]);
            }
            use tauri::Emitter;
            if let Some(app) = crate::system::APP.get() {
                let _ = app.emit("model-progress", v["data"].clone());
            }
            continue;
        }
        if resident {
            crate::model_lifecycle::finish(kind, ticket, v["ok"].as_bool() == Some(true));
        }
        if !crate::model_lifecycle::valid(kind, ticket) {
            return Err("已取消加载".into());
        }
        if v["ok"].as_bool() != Some(true) {
            let error = v["error"].as_str().unwrap_or("模型运行失败").to_owned();
            if resident { crate::model_lifecycle::stop(&r.child); *guard = None; }
            return Err(error);
        }
        return Ok(v["result"].clone());
    }
}
struct Server {
    child: Arc<Mutex<Child>>,
    port: u16,
    key: String,
    fingerprint: String,
    prepared: bool,
}
static HYMT: LazyLock<Mutex<Option<Server>>> = LazyLock::new(|| Mutex::new(None));
static HYMT_UPDATING: AtomicBool = AtomicBool::new(false);
static HYMT3: LazyLock<Mutex<Option<Server>>> = LazyLock::new(|| Mutex::new(None));
static HYMT3_UPDATING: AtomicBool = AtomicBool::new(false);
fn local_slot(engine: &str) -> (&'static Mutex<Option<Server>>, &'static AtomicBool) {
    if engine == "hymt3" {
        (&HYMT3, &HYMT3_UPDATING)
    } else {
        (&HYMT, &HYMT_UPDATING)
    }
}
pub fn release_automatic_models() {
    let Ok(config) = crate::config::read() else { return };
    crate::native_ocr::release(&config);
    crate::paddleocr_gguf::release(&config);
    for engine in ["hymt", "hymt3"] {
        let (slot, _) = local_slot(engine);
        if let Ok(mut slot) = slot.try_lock() {
            if crate::model_lifecycle::claim_automatic_release(engine, &config) {
                if let Some(server) = slot.take() { crate::model_lifecycle::stop(&server.child); }
            }
        }
    }
    for engine in ["argos", "ocr", "easyocr", "paddleocr"] {
        let handle = RUNTIMES.lock().ok().and_then(|r| r.get(engine).cloned());
        if let Some(handle) = handle {
            if let Ok(mut slot) = handle.try_lock() {
                if engine=="paddleocr" && slot.as_ref().is_some_and(|r|!crate::model_lifecycle::owns(engine,&r.child)) { *slot=None; }
                if slot.is_some() && crate::model_lifecycle::claim_automatic_release(engine, &config) {
                    if let Some(runtime) = slot.take() { crate::model_lifecycle::stop(&runtime.child); }
                }
            };
        }
    }
}
static ARGOS_UPDATING: AtomicBool = AtomicBool::new(false);
pub struct ModelUpdate(&'static AtomicBool);
impl Drop for ModelUpdate {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
pub fn begin_hymt_update_for(engine: &str) -> ModelUpdate {
    let (slot, updating) = local_slot(engine);
    updating.store(true, Ordering::Release);
    crate::model_lifecycle::cancel(engine);
    if let Ok(mut s) = slot.lock() {
        if let Some(server) = s.take() {
            crate::model_lifecycle::stop(&server.child);
        }
    }
    ModelUpdate(updating)
}
pub fn hymt_installed() -> bool {
    hymt_installed_for("hymt")
}
pub fn hymt_installed_for(engine: &str) -> bool {
    crate::config::read().ok().is_some_and(|c| {
        crate::hymt_models::run_spec(&crate::hymt_models::profile(&c, engine)).is_ok()
    })
}
fn hymt_prompt(text: &str, source: &str, target: &str) -> String {
    let name = |code: &str| match code {
        "zh" => "中文".to_string(),
        "en" => "英语".to_string(),
        _ => crate::providers::language(code),
    };
    if source == "zh" || target == "zh" {
        format!(
            "将以下{}文本翻译为{}，注意只需要输出翻译后的结果，不要额外解释：\n\n{}",
            name(source),
            name(target),
            text
        )
    } else {
        format!("Translate the following segment from {} into {}, without additional explanation.\n\n{}",crate::providers::language(source),crate::providers::language(target),text)
    }
}
fn hymt_prompt_with_references(text: &str, source: &str, target: &str, reference: &str) -> String {
    // HY-MT model card: https://huggingface.co/tencent/HY-MT1.5-7B-GGUF#prompt-template-for-contextual-translation
    if reference.contains("<translation_context>") {
        let task = if source == "zh" || target == "zh" {
            let target = if target == "zh" {
                "中文".into()
            } else if target == "en" {
                "英语".into()
            } else {
                crate::providers::language(target)
            };
            format!("参考上面的信息，把下面的文本翻译成{target}，注意不需要翻译上文，也不要额外解释：\n\n{text}")
        } else {
            format!("Refer to the information above and translate the following text into {}. Do not translate the preceding context or add explanations.\n\n{text}",crate::providers::language(target))
        };
        format!("{reference}{task}")
    } else {
        format!("{reference}{}", hymt_prompt(text, source, target))
    }
}
fn hymt3_prompt(text: &str, source: &str, target: &str, reference: &str) -> String {
    // Hy-MT3's official instructions use full language names and no system message.
    let name = |code: &str| match code {
        "zh" => "Simplified Chinese".to_owned(),
        "zht" => "Traditional Chinese".to_owned(),
        _ => crate::providers::language(code),
    };
    let direction = if source == "auto" {
        format!("into {}", name(target))
    } else {
        format!("from {} into {}", name(source), name(target))
    };
    let task = format!("Translate the following text {direction}. Only output the translated result without any additional explanation:\n\n{text}");
    if reference.trim().is_empty() {
        task
    } else {
        format!("Use the following context and preferred terminology only as reference material. Do not output or translate the reference material.\n\n{reference}\n\n{task}")
    }
}
fn copied_chinese_as_english(text: &str, output: &str, source: &str, target: &str) -> bool {
    ["zh", "zht"].contains(&source)
        && target == "en"
        && text.chars().filter(|c| ('一'..='鿿').contains(c)).count() >= 2
        && !output.chars().any(|c| c.is_ascii_alphabetic())
        && text.trim() == output.trim()
}
fn hymt_inner(
    text: &str,
    source: &str,
    target: &str,
    preload: bool,
    ticket: u64,
    selection: &Value,
    terminology: &str,
    load_only: bool,
) -> Result<String, String> {
    let engine = crate::hymt_models::engine_for_config(selection);
    let (slot, updating) = local_slot(engine);
    let mut server = slot.lock().map_err(|_| "HY-MT 正在使用中")?;
    if updating.load(Ordering::Acquire) {
        return Err("HY-MT 模型正在更新，请稍后重试".into());
    }
    if !crate::model_lifecycle::valid(engine, ticket) {
        return Err("已取消加载".into());
    }
    let preload = preload || crate::model_lifecycle::resident(engine);
    if crate::hymt_models::fingerprint(selection)
        != crate::hymt_models::fingerprint(&effective_hymt_config_for(
            &crate::config::read()?,
            engine,
        ))
    {
        return Err("HY-MT 设置已改变，请重新翻译".into());
    }
    let spec = crate::hymt_models::run_spec(selection)?;
    let same_live_model = server.as_ref().is_some_and(|s| {
        s.fingerprint == spec.fingerprint
            && s.child
                .lock()
                .ok()
                .is_some_and(|mut child| child.try_wait().ok().flatten().is_none())
    });
    if !same_live_model {
        crate::hymt_models::check_load_memory(selection)?;
    }
    if !crate::model_lifecycle::valid(engine, ticket) {
        return Err("已取消加载".into());
    }
    let path = &spec.model;
    let folder = &spec.folder;
    if server
        .as_ref()
        .is_some_and(|s| s.fingerprint != spec.fingerprint)
    {
        if let Some(old) = server.take() {
            crate::model_lifecycle::stop(&old.child);
        }
    }
    let modern = crate::hymt_models::third_generation(
        selection["hymt_model_id"]
            .as_str()
            .unwrap_or(crate::hymt_models::DEFAULT_MODEL),
    );
    let prompt_text = if load_only { "Hello." } else { text };
    let prompt = if modern {
        hymt3_prompt(prompt_text, source, target, terminology)
    } else {
        hymt_prompt_with_references(prompt_text, source, target, terminology)
    };
    let sampling: &[&str] = if modern {
        &["--top-k", "20", "--repeat-penalty", "1.05"]
    } else {
        &[]
    };
    let limit = (text.chars().count() * 3 + 96).clamp(128, 2048);
    if !preload {
        let _activity = crate::model_lifecycle::on_demand(engine, ticket, selection)?;
        let temp = crate::root()?
            .join("data/temp")
            .join(format!("hymt-{}.txt", crate::id()));
        std::fs::create_dir_all(temp.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&temp, &prompt).map_err(|e| e.to_string())?;
        let mut child = Command::new(folder.join(crate::system::executable("llama-cli")))
            .args(["-m"])
            .arg(&path)
            .arg("-f")
            .arg(&temp)
            .args([
                "-n",
                &limit.to_string(),
                "-c",
                "4096",
                "--temp",
                if modern { "0.7" } else { "0" },
                "--top-p",
                if modern { "0.6" } else { "1" },
                "--no-display-prompt",
                "--single-turn",
                "--no-warmup",
                "--no-perf",
                "--no-show-timings",
                "--log-disable",
                "--simple-io",
                "--no-escape",
                "--color",
                "off",
                "--log-colors",
                "off",
            ])
            .args(sampling)
            .args(&spec.args)
            .current_dir(folder)
            .inference_background()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        crate::system::track_child(&child)?;
        let mut stdout = child.stdout.take().ok_or("无法读取 HY-MT 输出")?;
        let reader = std::thread::spawn(move || {
            use std::io::Read;
            let mut bytes = Vec::new();
            stdout.read_to_end(&mut bytes).map(|_| bytes)
        });
        let child = crate::model_lifecycle::track(engine, child, ticket)?;
        let status = loop {
            if let Some(status) = child
                .lock()
                .map_err(|_| "模型进程锁定")?
                .try_wait()
                .map_err(|e| e.to_string())?
            {
                break status;
            }
            std::thread::sleep(Duration::from_millis(40));
        };
        let bytes = reader
            .join()
            .map_err(|_| "HY-MT 输出读取失败")?
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(temp);
        if !status.success() {
            return Err("HY-MT 推理已取消或进程失败".into());
        }
        let value = clean_hymt(&String::from_utf8_lossy(&bytes), &prompt)?;
        if value.is_empty() {
            Err("HY-MT 返回空译文".into())
        } else {
            Ok(value)
        }
    } else {
        if server.as_mut().is_some_and(|s| {
            s.child
                .lock()
                .ok()
                .is_none_or(|mut c| c.try_wait().ok().flatten().is_some())
        }) {
            *server = None
        }
        crate::model_lifecycle::loading(engine, ticket)?;
        crate::model_lifecycle::set_selection(engine, ticket, selection)?;
        if server.is_none() {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            drop(listener);
            let key = crate::system::random_token()?;
            let child = Command::new(folder.join(crate::system::executable("llama-server")))
                .arg("-m")
                .arg(&path)
                .args([
                    "--host",
                    "127.0.0.1",
                    "--port",
                    &port.to_string(),
                    "-c",
                    "4096",
                    "-np",
                    "1",
                    "--no-webui",
                    "--no-slots",
                ])
                .args(&spec.args)
                .env("LLAMA_API_KEY", &key)
                .current_dir(folder)
                .inference_background()
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?;
            crate::system::track_child(&child)?;
            let child = crate::model_lifecycle::track(engine, child, ticket)?;
            *server = Some(Server {
                child,
                port,
                key,
                fingerprint: spec.fingerprint.clone(),
                prepared: false,
            });
        }
        let s = server.as_mut().unwrap();
        let http = crate::providers::client(true)?;
        let base = format!("http://127.0.0.1:{}", s.port);
        let mut ready = s.prepared;
        for _ in 0..if ready { 0 } else { 300 } {
            if !crate::model_lifecycle::valid(engine, ticket) {
                return Err("已取消加载".into());
            }
            if s.child
                .lock()
                .map_err(|_| "模型进程锁定")?
                .try_wait()
                .map_err(|e| e.to_string())?
                .is_some()
            {
                return Err("HY-MT 常驻推理进程已退出".into());
            }
            if http
                .get(format!("{base}/health"))
                .bearer_auth(&s.key)
                .timeout(Duration::from_secs(1))
                .send()
                .ok()
                .is_some_and(|r| r.status().is_success())
            {
                ready = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(200))
        }
        if !ready {
            return Err("HY-MT 加载超时".into());
        }
        if load_only && s.prepared {
            return Ok(String::new());
        }
        let mut request = json!({"model":"hymt","messages":[{"role":"user","content":prompt}],"temperature":if modern {0.7}else{0.0},"max_tokens":limit});
        if modern {
            request["top_p"] = json!(0.6);
            request["top_k"] = json!(20);
            request["repeat_penalty"] = json!(1.05);
        }
        if load_only {
            // Exercise prompt processing and incremental decoding before the UI
            // reports "loaded". Synthetic output never enters history/context.
            request["max_tokens"] = json!(2);
            request["temperature"] = json!(0);
            request["cache_prompt"] = json!(false);
        }
        let v = crate::providers::response(
            http.post(format!("{base}/v1/chat/completions"))
                .bearer_auth(&s.key)
                .json(&request),
        )?;
        let output = v["choices"][0]["message"]["content"].as_str().ok_or("HY-MT 返回空译文")?;
        s.prepared = true;
        if load_only { return Ok(String::new()); }
        Some(output)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .ok_or("HY-MT 返回空译文".into())
    }
}
fn hymt(
    text: &str,
    source: &str,
    target: &str,
    preload: bool,
    selection: &Value,
    terminology: &str,
    ticket: u64,
) -> Result<String, String> {
    let engine = crate::hymt_models::engine_for_config(selection);
    let resident = preload || crate::model_lifecycle::resident(engine);
    let result = hymt_inner(
        text,
        source,
        target,
        preload,
        ticket,
        selection,
        terminology,
        false,
    );
    if resident {
        crate::model_lifecycle::finish(engine, ticket, result.is_ok());
    }
    result
}
pub fn effective_hymt_config_for(selected: &Value, engine: &str) -> Value {
    let mut effective = crate::hymt_models::profile(selected, engine);
    if crate::model_lifecycle::resident(engine) {
        if let Some(active) = crate::model_lifecycle::active_selection(engine) {
            for key in ["hymt_model_id", "hymt_device", "hymt_cpu_threads"] {
                effective[key] = active[key].clone();
            }
        }
    }
    effective
}
pub fn warm_hymt_selection(ticket: u64, selection: &Value) -> Result<(), String> {
    crate::model_lifecycle::set_selection(
        crate::hymt_models::engine_for_config(selection),
        ticket,
        selection,
    )?;
    let result = hymt_inner("", "en", "zh", true, ticket, selection, "", true).map(|_| ());
    if result.is_err() && crate::model_lifecycle::valid(crate::hymt_models::engine_for_config(selection), ticket) {
        crate::model_lifecycle::cancel(crate::hymt_models::engine_for_config(selection));
    }
    result
}
pub fn warm_hymt_for(engine: &str, ticket: u64) -> Result<(), String> {
    warm_hymt_selection(
        ticket,
        &crate::hymt_models::profile(&crate::config::read()?, engine),
    )
}
pub fn sync_preload(c: &Value) {
    let mut engines = Vec::new();
    if c["hymt_preload"].as_bool().unwrap_or(false) {
        if let Some(key) = c["translator_engine"]
            .as_str()
            .filter(|k| ["hymt", "argos"].contains(k))
        {
            engines.push(key.to_owned());
        }
    }
    if c["hymt3_preload"] == true && c["translator_engine"] == "hymt3" {
        engines.push("hymt3".into());
    }
    if c["ocr_preload"].as_bool().unwrap_or(false) {
        match c["ocr_engine"].as_str() {
            Some("RapidOCR") => engines.push("ocr".into()),
            Some("EasyOCR") => engines.push("easyocr".into()),
            Some("PaddleOCR-VL-1.8") => engines.push("paddleocr".into()),
            Some("Windows") if cfg!(windows) => engines.push("windowsocr".into()),
            Some("Tesseract") if crate::native_ocr::tesseract_available() => engines.push("tesseract".into()),
            _ => {}
        }
    }
    for key in engines {
        if crate::hymt_models::is_local(&key)
            && !crate::hymt_models::startup_allowed(&crate::hymt_models::profile(c, &key))
        {
            continue;
        }
        if !crate::model_lifecycle::resident(&key) {
            let source = c["ocr_translate_source_language"]
                .as_str()
                .unwrap_or("en")
                .to_owned();
            let target = c["ocr_translate_target_language"]
                .as_str()
                .unwrap_or("zh")
                .to_owned();
            let ticket = crate::model_lifecycle::epoch(&key);
            let _ = crate::model_lifecycle::loading(&key, ticket);
            crate::model_lifecycle::pin(&key, ticket);
            std::thread::spawn(move || {
                let _ = crate::model_lifecycle::warm(&key, &source, &target, ticket);
            });
        }
    }
}
static CACHE_LOCK: Mutex<()> = Mutex::new(());
pub fn translate(
    text: &str,
    source: &str,
    target: &str,
    engine: Option<&str>,
    auto_copy: bool,
) -> Result<String, String> {
    translate_with_library(text, source, target, engine, auto_copy, None)
}
pub fn translate_with_library(
    text: &str,
    source: &str,
    target: &str,
    engine: Option<&str>,
    auto_copy: bool,
    library: Option<&str>,
) -> Result<String, String> {
    translate_with_library_refresh(text, source, target, engine, auto_copy, library, false)
}
pub fn translate_with_library_refresh(
    text: &str,
    source: &str,
    target: &str,
    engine: Option<&str>,
    auto_copy: bool,
    library: Option<&str>,
    force: bool,
) -> Result<String, String> {
    translate_with_session(
        text, source, target, engine, auto_copy, library, force, None,
    )
}
pub fn translate_with_session(
    text: &str,
    source: &str,
    target: &str,
    engine: Option<&str>,
    auto_copy: bool,
    library: Option<&str>,
    force: bool,
    session: Option<&str>,
) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    if text.trim().is_empty() {
        return Err("请输入需要翻译的文字".into());
    }
    if text.len() > 200000 {
        return Err("文本过长，请使用文档翻译".into());
    }
    if source != "auto" && !crate::providers::language_exists(source)
        || !crate::providers::language_exists(target)
    {
        return Err("不支持的语言".into());
    }
    if source == target {
        return Err("原文与译文语言不能相同".into());
    }
    let selected = crate::config::read()?;
    let chosen_engine = engine
        .unwrap_or(selected["translator_engine"].as_str().unwrap_or("hymt"))
        .to_owned();
    let c = if crate::hymt_models::is_local(&chosen_engine) {
        effective_hymt_config_for(&selected, &chosen_engine)
    } else {
        selected
    };
    let id = chosen_engine.as_str();
    if !crate::api_presets::exists(id, &c) {
        return Err("翻译引擎无效".into());
    }
    let terminology = crate::glossary::context_with_library(text, source, target, library)?;
    if force {
        if let Some(label) = session {
            crate::translation_context::clear(label);
        }
    }
    let protocol = crate::api_presets::find(id, &c)
        .and_then(|p| p["provider"].as_str())
        .unwrap_or(id);
    let context = if c["result_context_enabled"] == true
        && [
            "hymt",
            "hymt3",
            "openai",
            "openai-compatible",
            "gemini",
            "anthropic",
        ]
        .contains(&protocol)
    {
        session
            .map(|label| {
                crate::translation_context::prepare(label, source, target, id, library, text)
            })
            .transpose()?
    } else {
        None
    };
    let reference = format!(
        "{}{}",
        context
            .as_ref()
            .map(|(_, hint)| hint.as_str())
            .unwrap_or(""),
        terminology.hint
    );
    let key = format!(
        "{:x}",
        Sha256::digest(
            format!(
                "{}|{id}|{source}|{target}|{}|terms:{}|{text}",
                if crate::hymt_models::is_local(id) {
                    "standalone-hymt-v5"
                } else {
                    "standalone-v3"
                },
                if crate::hymt_models::is_local(id) {
                    json!({"selection":crate::hymt_models::fingerprint(&c)})
                } else {
                    crate::api_presets::find(id, &c)
                        .cloned()
                        .unwrap_or_else(|| c["api_providers"][id].clone())
                },
                reference
            )
            .as_bytes()
        )
    );
    let cache_path = crate::root()?.join("data/translation-cache.json");
    let cached = std::fs::read(&cache_path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v[&key].as_str().map(str::to_owned))
        .filter(|value| !force && !copied_chinese_as_english(text, value, source, target));
    let translated = if let Some(value) = terminology.memory.filter(|_| !force) {
        value
    } else if let Some(value) = cached {
        value
    } else {
        let mut input = text.to_owned();
        let mut src = source;
        if source == "zht" {
            input = crate::system::chinese_script(&input, false)?;
            src = "zh"
        }
        let dst = if target == "zht" { "zh" } else { target };
        let mut output = String::new();
        if src == dst {
            output = input.clone()
        } else {
            let _model_use = if crate::hymt_models::is_local(id) || id == "argos" {
                Some(crate::model_lifecycle::begin_use(id, session)?)
            } else { None };
            let chunks = split_chunks(
                &input,
                match id {
                    "hymt" | "hymt3" => 1000,
                    "mymemory" => 450,
                    "lingva" => 1500,
                    _ => 3500,
                },
            );
            for part in chunks {
                let value = match id {
                    "hymt" | "hymt3" => hymt(
                        &part,
                        src,
                        dst,
                        c["hymt_preload"].as_bool().unwrap_or(false) || c["model_release_policy"] != "request",
                        &c,
                        &reference,
                        _model_use.as_ref().unwrap().ticket(),
                    )?,
                    "argos" => runtime(
                        "argos",
                        json!({"action":"argos_translate","text":part,"source":src,"target":dst,"session":session,"load_epoch":_model_use.as_ref().unwrap().ticket()}),
                    )?["text"]
                        .as_str()
                        .ok_or("Argos 未返回译文")?
                        .to_owned(),
                    _ => {
                        crate::providers::translate_with_terms(&part, src, dst, id, &c, &reference)?
                    }
                };
                if copied_chinese_as_english(&part, &value, src, dst) {
                    return Err("翻译引擎返回了原文，未生成英文译文；请重试或切换引擎".into());
                }
                if !output.is_empty() {
                    output.push('\n')
                }
                output.push_str(value.trim());
            }
        }
        if target == "zht" {
            output = crate::system::chinese_script(&output, true)?
        }
        let _g = CACHE_LOCK.lock().map_err(|_| "缓存锁定")?;
        let mut cache = std::fs::read(&cache_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .unwrap_or(json!({}));
        if let Some(o) = cache.as_object_mut() {
            while o.len() >= 200 {
                let k = o.keys().next().cloned().unwrap();
                o.remove(&k);
            }
            o.insert(key, json!(output));
        }
        crate::config::atomic(&cache_path, &cache)?;
        output
    };
    let _ = crate::config::record(
        "translation",
        json!({"original":text,"translated":translated,"language":target,"source_language":source,"target_language":target}),
    );
    if let Some((ticket, _)) = context {
        crate::translation_context::finish(ticket, text, &translated);
    }
    if auto_copy {
        crate::system::copy_text(&translated)?
    }
    Ok(translated)
}
pub fn models(action: &str, pair: Option<Vec<String>>, refresh: bool) -> Result<Value, String> {
    let _install = if action != "catalog" {
        Some(
            crate::model_tools::INSTALL
                .try_lock()
                .map_err(|_| "另一个模型任务正在运行")?,
        )
    } else {
        None
    };
    let _update = if action != "catalog" {
        ARGOS_UPDATING.store(true, Ordering::Release);
        restart_runtime("argos");
        Some(ModelUpdate(&ARGOS_UPDATING))
    } else {
        None
    };
    let request = match action {
        "catalog" => json!({"action":"argos_catalog","refresh":refresh}),
        "install" | "remove" => {
            let p = pair.ok_or("请选择语言方向")?;
            if p.len() != 2
                || p.iter()
                    .any(|s| s.len() > 8 || !s.bytes().all(|b| b.is_ascii_lowercase()))
            {
                return Err("语言方向无效".into());
            }
            json!({"action":if action=="install"{"argos_install"}else{"argos_remove"},"pair":p})
        }
        _ => return Err("模型操作无效".into()),
    };
    let mut v = if action == "install" {
        crate::install_jobs::run("Argos 模型", || runtime("model-manager", request))?
    } else {
        runtime("model-manager", request)?
    };
    if action != "catalog" {
        restart_runtime("argos");
    }
    v["hymt_installed"] = json!(hymt_installed());
    v["hymt3_installed"] = json!(hymt_installed_for("hymt3"));
    Ok(v)
}
pub fn shutdown() {
    for engine in ["hymt", "hymt3"] {
        let _update = begin_hymt_update_for(engine);
    }
    if let Ok(r) = RUNTIMES.lock() {
        for handle in r.values() {
            if let Ok(mut h) = handle.lock() {
                if let Some(child) = h.take() {
                    crate::model_lifecycle::stop(&child.child);
                }
            }
        }
    }
}

// CLI output is a terminal transcript, not a completion response. In b9048 the
// user message is echoed even with --no-display-prompt, and truncated at 500
// *bytes*, which can split a UTF-8 character. Strip controls before matching the
// exact wire echo, including the replacement character produced at that split.
fn strip_terminal_controls(raw: &str) -> String {
    let mut chars = raw.chars().peekable();
    let mut out = String::with_capacity(raw.len());
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' || c == '\u{1b}' && chars.next_if_eq(&'\\').is_some() {
                            break;
                        }
                    }
                }
                _ => {}
            },
            c if c.is_control() && !['\n', '\r', '\t'].contains(&c) => {}
            _ => out.push(c),
        }
    }
    out
}
fn clean_hymt(raw: &str, prompt: &str) -> Result<String, String> {
    let normalized = strip_terminal_controls(raw).replace("\r\n", "\n");
    let truncated = format!(
        "> {} ... (truncated)",
        String::from_utf8_lossy(&prompt.as_bytes()[..prompt.len().min(500)])
    );
    let was_truncated = prompt.len() > 500;
    let truncated = strip_terminal_controls(&truncated).replace("\r\n", "\n");
    let prompt = strip_terminal_controls(prompt).replace("\r\n", "\n");
    let mut text = normalized.as_str();
    if was_truncated && text.contains(&truncated) {
        let index = text.find(&truncated).unwrap();
        text = &text[index + truncated.len()..];
    } else if let Some(index) = text.rfind(&prompt) {
        text = &text[index + prompt.len()..]
    } else if let Some(start) = text.find("> ") {
        if let Some(end) = text[start + 2..].find(" ... (truncated)") {
            let echo = &text[start + 2..start + 2 + end];
            if prompt.starts_with(echo) {
                text = &text[start + 2 + end + " ... (truncated)".len()..]
            }
        }
    }
    for marker in ["<｜hy_Assistant｜>", "<|assistant|>", "Assistant:"] {
        if let Some(i) = text.rfind(marker) {
            text = &text[i + marker.len()..]
        }
    }
    for marker in [
        "<｜hy_place▁holder▁no▁2｜>",
        "<｜hy_place▁holder▁no▁8｜>",
        "<｜hy_User｜>",
        "<|end|>",
        "</s>",
        "Exiting...",
        "llama_perf_",
        "[end of text]",
    ] {
        if let Some(i) = text.find(marker) {
            text = &text[..i]
        }
    }
    let lines: Vec<_> = text
        .lines()
        .filter(|l| {
            let s = l.trim();
            !s.chars().all(|c| "▄▀█ \t".contains(c))
                && !([
                    "Loading model...",
                    "available commands:",
                    "/exit",
                    "/regen",
                    "/clear",
                    "/read",
                    "/glob",
                    "build      :",
                    "model      :",
                    "modalities :",
                ]
                .iter()
                .any(|p| s.starts_with(p)))
        })
        .collect();
    let value = lines.join("\n");
    let value = value.trim();
    if value.contains("<｜hy_") {
        return Err("HY-MT 返回控制标记，请缩小文本后重试".into());
    }
    let value = if value.to_ascii_lowercase().starts_with("translation:") {
        value[12..].trim()
    } else {
        value
    };
    if value.is_empty() {
        Err("HY-MT 返回空译文".into())
    } else {
        Ok(value.to_owned())
    }
}
fn split_chunks(text: &str, limit: usize) -> Vec<String> {
    let mut rest = text;
    let mut parts = Vec::new();
    while rest.len() > limit {
        let end = rest
            .char_indices()
            .take_while(|(i, _)| *i <= limit)
            .map(|(i, _)| i)
            .last()
            .unwrap_or(limit);
        let half = end / 2;
        let natural = rest[..end]
            .char_indices()
            .filter(|(i, c)| *i >= half && (c.is_whitespace() || "。！？.!?;；".contains(*c)))
            .map(|(i, c)| i + c.len_utf8())
            .last()
            .unwrap_or(end);
        parts.push(rest[..natural].to_owned());
        rest = &rest[natural..]
    }
    if !rest.is_empty() {
        parts.push(rest.to_owned())
    }
    parts
}

pub fn restart_runtime(kind: &str) {
    if let Ok(map) = RUNTIMES.lock() {
        if let Some(handle) = map.get(kind) {
            if let Ok(mut slot) = handle.lock() {
                if let Some(r) = slot.take() {
                    crate::model_lifecycle::stop(&r.child);
                    crate::model_lifecycle::cancel(kind);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_resident_models_override_the_next_selected_profile() {
        let c = crate::config::defaults();
        let mut running = crate::hymt_models::profile(&c, "hymt3");
        running["hymt_model_id"] = json!("mt3-7b-iq2");
        running["hymt_device"] = json!("Vulkan0");
        let ticket = crate::model_lifecycle::epoch("hymt3");
        {
            let _activity = crate::model_lifecycle::on_demand("hymt3", ticket, &running).unwrap();
            let states = crate::model_lifecycle::snapshot();
            assert_eq!(states["hymt3"], "running");
            assert_eq!(states["hymt3_active"]["hymt_device"], "Vulkan0");
            let next = effective_hymt_config_for(&c, "hymt3");
            assert_eq!(next["hymt_model_id"], c["hymt3_model_id"]);
            assert_eq!(next["hymt_device"], c["hymt3_device"]);
        }
        assert_eq!(crate::model_lifecycle::snapshot()["hymt3"], "unloaded");
        crate::model_lifecycle::loading("hymt3", ticket).unwrap();
        crate::model_lifecycle::set_selection("hymt3", ticket, &running).unwrap();
        assert_eq!(effective_hymt_config_for(&c, "hymt3")["hymt_model_id"], "mt3-7b-iq2");
        assert_eq!(effective_hymt_config_for(&c, "hymt3")["hymt_device"], "Vulkan0");
        crate::model_lifecycle::cancel("hymt3");
    }
    #[test]
    fn contextual_hymt_prompt_translates_only_the_current_segment() {
        let p = hymt_prompt_with_references(
            "It decays.",
            "en",
            "zh",
            "<translation_context>Earlier text.</translation_context>\n",
        );
        assert!(p.contains("不需要翻译上文"));
        assert!(p.ends_with("It decays."));
        let p = hymt_prompt_with_references(
            "Dies zerfällt.",
            "de",
            "en",
            "<translation_context>Earlier text.</translation_context>\n",
        );
        assert!(p.contains("Do not translate the preceding context"));
        assert!(p.contains("English"));
        assert_eq!(
            hymt_prompt_with_references("Test", "en", "zh", ""),
            hymt_prompt("Test", "en", "zh")
        );
    }
    #[test]
    fn hymt3_prompts_keep_direction_and_reference_material_separate() {
        let prompt = hymt3_prompt(
            "Current segment.",
            "en",
            "zht",
            "<translation_context>Earlier pair.</translation_context>",
        );
        assert!(prompt.contains("from English into Traditional Chinese"));
        assert!(prompt.contains("Do not output or translate the reference material"));
        assert!(prompt.ends_with("Current segment."));
        let auto = hymt3_prompt("Bonjour", "auto", "ja", "");
        assert!(auto.contains("into Japanese"));
        assert!(!auto.contains("from auto"));
        assert!(
            hymt3_prompt("你好", "zh", "en", "").contains("from Simplified Chinese into English")
        );
    }
    #[test]
    fn hymt_prompts_keep_source_and_target_directions() {
        let en = hymt_prompt("你好", "zh", "en");
        assert!(en.contains("中文文本翻译为英语"));
        let zh = hymt_prompt("Hello", "en", "zh");
        assert!(zh.contains("英语文本翻译为中文"));
        assert_ne!(en, zh);
    }
    #[test]
    fn chinese_echo_is_not_a_valid_english_cache_hit() {
        assert!(copied_chinese_as_english(
            "机器学习",
            "机器学习",
            "zh",
            "en"
        ));
        assert!(!copied_chinese_as_english(
            "机器学习",
            "Machine learning",
            "zh",
            "en"
        ));
        assert!(!copied_chinese_as_english("E=mc²", "E=mc²", "zh", "en"));
        assert!(!copied_chinese_as_english(
            "机器学习",
            "机器学习",
            "zh",
            "zht"
        ));
    }
    #[test]
    fn chunks_preserve_unicode_and_references() {
        let input = "Machine learning [27] improves 核物理。 ".repeat(100);
        let chunks = split_chunks(&input, 1000);
        assert!(chunks.len() > 1);
        assert_eq!(chunks.concat(), input);
        assert!(chunks.iter().all(|s| s.len() <= 1000));
    }
    #[test]
    fn cli_output_keeps_translation_only() {
        let prompt = "Translate text";
        let raw =
            format!("Loading model...\nbuild      : test\n> {prompt}\n机器学习。\nExiting...");
        assert_eq!(clean_hymt(&raw, prompt).unwrap(), "机器学习。");
    }
    #[test]
    fn cli_colored_truncated_term_prompt_never_becomes_translation() {
        let prefix = "Use the following preferred translations only for matching terms in the source. Do not output this reference list:\n";
        for padding in 0..8 {
            let prompt = format!(
                "{prefix}{}{}\n将以下英语文本翻译为中文：\nSeveral protocols are proposed.",
                "x".repeat(padding),
                "中子 翻译成 neutron\n".repeat(50)
            );
            let prompt = if padding >= 4 {
                prompt.replace('\n', "\r\n")
            } else {
                prompt
            };
            let mut transcript = b"Loading model...\r\n\x1b[1m\x1b[32m\r\n> ".to_vec();
            transcript.extend_from_slice(&prompt.as_bytes()[..500]);
            transcript.extend_from_slice(b" ... (truncated)\r\n\x1b[0m\n");
            transcript.extend_from_slice("提出了几种方案。\nExiting...".as_bytes());
            assert_eq!(
                clean_hymt(&String::from_utf8_lossy(&transcript), &prompt).unwrap(),
                "提出了几种方案。"
            );
        }
    }
    #[test]
    fn terminal_control_cleanup_keeps_utf8_and_legitimate_quotes() {
        let raw = "\u{1b}]0;title\u{7}\u{1b}[32m> Translate\u{1b}[0m\n> 原文中的引用。\nExiting...";
        assert_eq!(clean_hymt(raw, "Translate").unwrap(), "> 原文中的引用。");
        assert_eq!(
            clean_hymt("文本 ... (truncated) 也是正文。", "different prompt").unwrap(),
            "文本 ... (truncated) 也是正文。"
        );
    }
}
