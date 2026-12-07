use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};
static LOCK: Mutex<()> = Mutex::new(());
struct ReadCache {
    path: PathBuf,
    modified: Option<SystemTime>,
    len: u64,
    value: Value,
}
static READ_CACHE: Mutex<Option<ReadCache>> = Mutex::new(None);
#[cfg(any(test, feature = "test-harness"))]
static PHYSICAL_READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(any(test, feature = "test-harness"))]
pub fn physical_reads() -> usize {
    PHYSICAL_READS.load(std::sync::atomic::Ordering::Relaxed)
}
fn stamp(path: &Path) -> (Option<SystemTime>, u64) {
    path.metadata()
        .map(|m| (m.modified().ok(), m.len()))
        .unwrap_or((None, 0))
}
pub fn invalidate() {
    if let Ok(mut c) = READ_CACHE.lock() {
        *c = None
    }
}
pub fn defaults() -> Value {
    json!({"translator_engine":"hymt","ocr_engine":"RapidOCR","paddleocr_vl_device":"cpu","paddleocr_vl_model_id":"bf16","paddleocr_vl_cpu_threads":0,"paddleocr_vl_python_path":"","hymt_preload":false,"model_release_policy":"window","model_idle_minutes":5,"ocr_model_release_policy":"window","ocr_model_idle_minutes":5,"hymt3_preload":false,"hymt3_model_id":"mt3-1.8b-q4_k_m","hymt3_device":"cpu","hymt3_cpu_threads":0,"hymt_model_id":"1.8b-q4_k_m","hymt_device":"cpu","hymt_cpu_threads":0,"download_threads":4,"history":false,"copy_history":false,"result_context_enabled":true,"copy_translated_text":false,"ocr_translate_source_language":"en","ocr_translate_target_language":"zh","selection_translate_source_language":"en","selection_translate_target_language":"zh","translate_hotkey":"Ctrl+Alt+T","copy_hotkey":"Ctrl+Alt+C","translate_selection_hotkey":"Ctrl+Alt+Q","translate_replace_selection_hotkey":"","fullscreen_translate_hotkey":"","game_translate_hotkey":"Ctrl+Alt+G","toggle_window_hotkey":"Ctrl+Shift+Space","api_providers":{},"api_presets":null,"interface_language":"zh","start_minimized":false,"autostart":false,"theme":"light","font_size":14,"sentence_highlight_enabled":true,"sentence_highlight_color":"#60a5fa","result_toolbar":crate::toolbar::defaults(),"result_styles":crate::popup_style::defaults(),"result_toolbar_preview_widths":crate::toolbar::preview_widths(&Value::Null),"result_open_behavior":"previous","remember_result_geometry":false,"remember_main_geometry":false,"ocr_preload":false,"close_behavior":"tray","reuse_selection_window":true,"reuse_ocr_window":true,"share_translation_window":true,"clipboard_interval":500,"dynamic_source_language":"en","dynamic_target_language":"zh","dynamic_opacity":88,"dynamic_initial_translate":false,"dynamic_pause_inactive":true,"dynamic_separate_window":false,"dynamic_show_toolbar":true,"dynamic_capture_hotkey":"Ctrl+Alt+Enter","dynamic_capture_scope":"last","reuse_dynamic_window":true,"hide_on_quick_actions":true,"freeze_screen_on_ocr":false,"capture_confirmation":"instant","capture_line_style":"solid","capture_line_width":2,"capture_line_color":"#3985ff","dim_screen_during_ocr":false,"ocr_dim_strength":60})
}
pub fn atomic(path: &Path, value: &Value) -> Result<(), String> {
    atomic_serializable(path, value)
}
pub fn atomic_serializable<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    fs::create_dir_all(path.parent().ok_or("目录无效")?).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("{}.tmp", crate::id()));
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}
pub fn read() -> Result<Value, String> {
    let path = crate::root()?.join("data/config.json");
    let before = stamp(&path);
    if let Some(c) = READ_CACHE
        .lock()
        .map_err(|_| "设置缓存正在使用中")?
        .as_ref()
        .filter(|c| c.path == path && (c.modified, c.len) == before)
    {
        return Ok(c.value.clone());
    }
    #[cfg(any(test, feature = "test-harness"))]
    PHYSICAL_READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut v = defaults();
    if path.exists() {
        let old: Value = serde_json::from_slice(&fs::read(&path).map_err(|e| e.to_string())?)
            .map_err(|_| "设置文件格式无效，请恢复备份")?;
        if let Some(o) = old.as_object() {
            for (k, val) in o {
                v[k] = val.clone()
            }
            if !o.contains_key("result_styles") { v["result_styles"] = Value::Null; }
        }
    } else {
        atomic(&path, &v)?
    }
    let engine = v["translator_engine"]
        .as_str()
        .unwrap_or("hymt")
        .to_lowercase();
    v["translator_engine"] = json!(match engine.as_str() {
        "hy-mt" | "hy-mt1.5" => "hymt",
        "hy-mt3" => "hymt3",
        "custom api" => "openai-compatible",
        "deepl api" => "deepl",
        _ => engine.as_str(),
    });
    let theme = v["theme"].as_str().unwrap_or("light").to_lowercase();
    v["theme"] = json!(match theme.as_str() {
        "dark" | "темная" | "тёмная" | "深色" | "暗色" => "dark",
        "system" | "auto" | "системная" | "跟随系统" => "system",
        _ => "light",
    });
    if !v["font_size"]
        .as_u64()
        .is_some_and(|n| (12..=24).contains(&n))
    {
        v["font_size"] = json!(14);
    }
    let migrated = crate::api_presets::migrate(&mut v);
    if crate::api_presets::normalize_ocr_engine(&mut v) || migrated {
        atomic(&crate::root()?.join("data/config.json"), &v)?;
    }
    v["result_styles"] = crate::popup_style::from_settings(&v);
    v["result_toolbar"] =
        crate::toolbar::clean(&v["result_toolbar"]).unwrap_or_else(|_| crate::toolbar::defaults());
    v["result_toolbar_preview_widths"] =
        crate::toolbar::preview_widths(&v["result_toolbar_preview_widths"]);
    let after = stamp(&path);
    if after == before {
        *READ_CACHE.lock().map_err(|_| "设置缓存正在使用中")? = Some(ReadCache {
            path,
            modified: after.0,
            len: after.1,
            value: v.clone(),
        });
    }
    Ok(v)
}
pub fn public() -> Result<Value, String> {
    let mut v = read()?;
    v["api_presets"] = crate::api_presets::public_list(&v);
    if let Some(profiles) = v["api_providers"].as_object_mut() {
        for p in profiles.values_mut() {
            if let Some(o) = p.as_object_mut() {
                o.retain(|k, _| ["url", "model", "vision", "direct"].contains(&k.as_str()));
            }
        }
    }
    for (k, old) in [
        ("screenshot_hotkey", "translate_hotkey"),
        ("selection_hotkey", "translate_selection_hotkey"),
        ("replace_hotkey", "translate_replace_selection_hotkey"),
        ("fullscreen_hotkey", "fullscreen_translate_hotkey"),
        ("game_hotkey", "game_translate_hotkey"),
        ("toggle_hotkey", "toggle_window_hotkey"),
    ] {
        v[k] = v[old].clone()
    }
    v["result_toolbar"] =
        crate::toolbar::clean(&v["result_toolbar"]).unwrap_or_else(|_| crate::toolbar::defaults());
    v["result_toolbar_preview_widths"] =
        crate::toolbar::preview_widths(&v["result_toolbar_preview_widths"]);
    Ok(v)
}
pub fn save(values: Value) -> Result<(), String> {
    let _g = LOCK.lock().map_err(|_| "设置正在使用中")?;
    let old = read()?;
    let mut next = old.clone();
    let object = values.as_object().ok_or("设置无效")?;
    for (k, v) in object {
        if k == "result_styles" {
            next[k] = crate::popup_style::clean(v);
            continue;
        }
        if k == "result_toolbar_preview_widths" {
            next[k] = crate::toolbar::preview_widths(v);
            continue;
        }
        if k == "result_toolbar" {
            next[k] = crate::toolbar::clean(v)?;
            continue;
        }
        if k == "api_presets" {
            next[k] = crate::api_presets::clean_list(v)?;
            continue;
        }
        if k == "api_providers" {
            let profiles = v.as_object().ok_or("接口设置无效")?;
            let mut clean = json!({});
            for (id, profile) in profiles {
                clean[id] = crate::providers::clean_profile(id, profile)?;
            }
            next[k] = clean;
            continue;
        }
        if k == "api_provider" {
            let id = v["id"].as_str().ok_or("接口无效")?;
            let p = crate::providers::clean_profile(id, &v["profile"])?;
            next["api_providers"][id] = p;
            continue;
        }
        if k == "dynamic_refresh_shortcut" {
            let key = v.as_str().ok_or("快捷键无效")?;
            if !key.is_empty() {
                if !key.contains('+') {
                    return Err("请使用修饰键加字母、数字、Enter 或 F1–F12".into());
                }
                crate::system::parse_hotkey(key)?;
            }
        } else if k.ends_with("hotkey") {
            let s = v.as_str().ok_or("快捷键无效")?;
            if !s.is_empty() {
                crate::system::parse_hotkey(s)?;
            }
        } else if [
            "sentence_highlight_enabled",
            "history",
            "copy_history",
            "result_context_enabled",
            "copy_translated_text",
            "hymt_preload",
            "hymt3_preload",
            "autostart",
            "start_minimized",
            "close_on_outside_click",
            "remember_result_geometry",
            "remember_main_geometry",
            "ocr_preload",
            "reuse_selection_window",
            "reuse_ocr_window",
            "reuse_dynamic_window",
            "share_translation_window",
            "dynamic_initial_translate",
            "dynamic_pause_inactive",
            "dynamic_separate_window",
            "dynamic_show_toolbar",
            "hide_on_quick_actions",
            "freeze_screen_on_ocr",
            "dim_screen_during_ocr",
        ]
        .contains(&k.as_str())
        {
            if !v.is_boolean() {
                return Err("开关选项无效".into());
            }
        } else if [
            "hymt_model_id",
            "hymt_device",
            "hymt_cpu_threads",
            "hymt3_model_id",
            "hymt3_device",
            "hymt3_cpu_threads",
        ]
        .contains(&k.as_str())
        {
            // Validate the complete selection after all fields have been merged.
        } else if ["model_release_policy", "ocr_model_release_policy"].contains(&k.as_str()) {
            if !matches!(v.as_str(), Some("window" | "idle" | "app" | "request")) { return Err("模型释放策略无效".into()); }
        } else if ["model_idle_minutes", "ocr_model_idle_minutes"].contains(&k.as_str()) {
            if !v.as_u64().is_some_and(|n| n <= 60) { return Err("模型空闲时间应为 0–60 分钟，0 表示自动".into()); }
        } else if k == "interface_language" {
            if !v.as_str().is_some_and(crate::localization::supported) {
                return Err("界面语言仅支持英语、简体中文、繁体中文和日语".into());
            }
        } else if k.ends_with("_language") {
            if !v
                .as_str()
                .is_some_and(|s| crate::providers::language_exists(s))
            {
                return Err("语言选项无效".into());
            }
        } else if k == "translator_engine" {
            if !crate::api_presets::exists(v.as_str().unwrap_or(""), &next) {
                return Err("翻译引擎无效".into());
            }
        } else if k == "paddleocr_vl_model_id" {
            if !v.as_str().is_some_and(crate::paddleocr_vl::model_valid) {return Err("PaddleOCR-VL 模型无效".into());}
        } else if k == "paddleocr_vl_cpu_threads" {
            if !v.as_u64().is_some_and(|n|n<=256) {return Err("CPU 线程数应为 0–256".into());}
        } else if k == "paddleocr_vl_device" {
            if !v.as_str().is_some_and(|s| s=="cuda" || crate::hymt_models::device_id(s)) { return Err("PaddleOCR-VL 设备无效".into()); }
        } else if k == "ocr_engine" {
            if !crate::api_presets::ocr_exists(v.as_str().unwrap_or(""), &next) {
                return Err("OCR 引擎无效".into());
            }
        } else if k == "tesseract_path" || k == "easyocr_python_path" || k == "paddleocr_vl_python_path" {
            if !v
                .as_str()
                .is_some_and(|s| s.is_empty() || std::path::Path::new(s).is_file())
            {
                return Err("OCR 引擎程序路径无效".into());
            }
        } else if k == "dynamic_capture_scope" {
            if !["last", "all"].contains(&v.as_str().unwrap_or("")) {
                return Err("请选择最后操作的小窗或全部实时翻译小窗".into());
            }
        } else if k == "result_open_behavior" {
            if !["defaults", "previous"].contains(&v.as_str().unwrap_or("")) {
                return Err("请选择使用默认设置或延续上次小窗选项".into());
            }
        } else if k == "close_behavior" {
            if !["tray", "exit"].contains(&v.as_str().unwrap_or("")) {
                return Err("关闭行为无效".into());
            }
        } else if k == "theme" {
            if !["light", "dark", "system"].contains(&v.as_str().unwrap_or("")) {
                return Err("主题无效".into());
            }
        } else if k == "capture_line_style" {
            if !["solid", "dashed", "longdash", "dotted", "dashdot"]
                .contains(&v.as_str().unwrap_or(""))
            {
                return Err("选框线型无效".into());
            }
        } else if k == "capture_line_color" {
            if !v.as_str().is_some_and(|s| s.len() == 7 && s.starts_with('#') && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)) {
                return Err("选框颜色无效".into());
            }
        } else if k == "capture_line_width" {
            if !v.as_u64().is_some_and(|n| (1..=6).contains(&n)) {
                return Err("选框粗细应为 1–6 像素".into());
            }
        } else if k == "capture_confirmation" {
            if !["instant", "adjust"].contains(&v.as_str().unwrap_or("")) {
                return Err("截图确认模式无效".into());
            }
        } else if k == "clipboard_interval" {
            if !v.as_u64().is_some_and(|n| (200..=10000).contains(&n)) {
                return Err("剪贴板检测间隔应为 200–10000 毫秒".into());
            }
        } else if k == "download_threads" {
            if !v.as_u64().is_some_and(|n| (1..=8).contains(&n)) {
                return Err("下载线程数应为 1–8".into());
            }
        } else if k == "sentence_highlight_color" {
            if !v.as_str().is_some_and(|s| {
                s.len() == 7
                    && s.starts_with('#')
                    && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            }) {
                return Err("高亮颜色无效".into());
            }
        } else if k == "font_size" {
            if !v.as_u64().is_some_and(|n| (12..=24).contains(&n)) {
                return Err("字号应为 12–24".into());
            }
        } else if k == "ocr_dim_strength" {
            if !v.as_u64().is_some_and(|n| n <= 80) {
                return Err("截图变暗强度应为 0–80".into());
            }
        } else if k == "ocr_dim_strength" {
            if !v.as_u64().is_some_and(|n| n <= 80) {
                return Err("截图变暗强度应为 0–80".into());
            }
        } else if k == "dynamic_opacity" {
            if !v.as_u64().is_some_and(|n| n <= 100) {
                return Err("翻译背景透明度应为 0–100".into());
            }
        } else if k == "dynamic_interval" {
            if !v.as_u64().is_some_and(|n| (500..=60000).contains(&n)) {
                return Err("刷新间隔应为 500–60000 毫秒".into());
            }
        } else if k != "result_window_preferences" {
            return Err(format!("不支持的设置项：{k}"));
        }
        next[k] = v.clone();
    }
    if next["translator_engine"]
        .as_str()
        .is_some_and(|id| id.starts_with("preset:") && !crate::api_presets::exists(id, &next))
    {
        next["translator_engine"] = json!("hymt");
    }
    crate::api_presets::normalize_ocr_engine(&mut next);
    for mode in ["ocr_translate", "selection_translate", "dynamic"] {
        if next[format!("{mode}_source_language")] == next[format!("{mode}_target_language")] {
            return Err("原文与译文语言不能相同".into());
        }
    }
    for engine in ["hymt", "hymt3"] {
        crate::hymt_models::validate(&crate::hymt_models::profile(&next, engine))?;
    }
    let hotkeys_changed = object
        .iter()
        .any(|(k, v)| k.ends_with("hotkey") && old[k] != *v);
    // Reconcile explicit saves too: migrate old registrations and repair moved executables.
    let startup_requested = object.contains_key("autostart")
        && (cfg!(windows) || old["autostart"] != next["autostart"]);
    if hotkeys_changed {
        crate::system::configure_hotkeys(&next)?;
    }
    if startup_requested {
        if let Err(e) = crate::system::autostart(next["autostart"].as_bool().unwrap_or(false)) {
            if hotkeys_changed {
                let _ = crate::system::configure_hotkeys(&old);
            }
            return Err(e);
        }
    }
    if let Err(e) = atomic(&crate::root()?.join("data/config.json"), &next) {
        if hotkeys_changed {
            let _ = crate::system::configure_hotkeys(&old);
        }
        if startup_requested {
            let _ = crate::system::autostart(old["autostart"].as_bool().unwrap_or(false));
        }
        return Err(e);
    }
    // Model/device/thread choices are pending settings; saving never changes residency.
    invalidate();
    crate::model_lifecycle::wake_cleanup();
    if next["result_context_enabled"] != true {
        crate::translation_context::clear_all();
    }
    if old["dynamic_interval"] != next["dynamic_interval"] {
        crate::dynamic::interval_changed(next["dynamic_interval"].as_u64().unwrap_or(2000));
    }
    if old["interface_language"] != next["interface_language"] {
        crate::localization::changed(next["interface_language"].as_str().unwrap_or("zh"));
    }
    Ok(())
}
static HISTORY_LOCK: Mutex<()> = Mutex::new(());
fn history_paths(kind: &str) -> Result<(PathBuf, PathBuf), String> {
    let name = match kind {
        "translation" => "translation_history.json",
        "copy" => "copy_history.json",
        _ => return Err("记录类型无效".into()),
    };
    let legacy = crate::root()?.join("data").join(name);
    let journal = legacy.with_extension("jsonl");
    Ok((legacy, journal))
}
struct HistorySnapshot {
    legacy: Vec<Value>,
    journal: Option<fs::File>,
    len: u64,
}
impl HistorySnapshot {
    fn open(legacy: &Path, journal: &Path) -> Result<Self, String> {
        let legacy = if legacy.exists() {
            serde_json::from_slice::<Vec<Value>>(&fs::read(legacy).map_err(|e| e.to_string())?)
                .map_err(|_| "历史记录格式无效")?
        } else {
            vec![]
        };
        let journal = match fs::File::open(journal) {
            Ok(f) => Some(f),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        let len = journal
            .as_ref()
            .map(|f| f.metadata().map(|m| m.len()))
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or(0);
        Ok(Self {
            legacy,
            journal,
            len,
        })
    }
    fn visit(&mut self, mut visit: impl FnMut(&Value)) -> Result<(), String> {
        use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
        for row in &self.legacy {
            visit(row)
        }
        if let Some(file) = self.journal.as_mut() {
            file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
            let mut reader = BufReader::new(file.take(self.len));
            let mut line = vec![];
            loop {
                line.clear();
                if reader
                    .read_until(b'\n', &mut line)
                    .map_err(|e| e.to_string())?
                    == 0
                {
                    break;
                }
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                match serde_json::from_slice::<Value>(&line) {
                    Ok(row) => visit(&row),
                    Err(_) if !line.ends_with(b"\n") => break,
                    Err(_) => return Err("历史记录格式无效".into()),
                }
            }
        }
        Ok(())
    }
}
pub fn history(kind: &str) -> Result<Value, String> {
    let (a, b) = history_paths(kind)?;
    let mut snapshot = HistorySnapshot::open(&a, &b)?;
    let mut rows = vec![];
    snapshot.visit(|r| rows.push(r.clone()))?;
    Ok(json!(rows))
}
fn history_matches(row: &Value, source: &str, target: &str, query: &str) -> bool {
    (source.is_empty() || row["source_language"].as_str() == Some(source))
        && (target.is_empty()
            || row["target_language"].as_str().or(row["language"].as_str()) == Some(target))
        && (query.is_empty()
            || ["original", "translated", "text", "group"]
                .iter()
                .any(|key| {
                    row[*key]
                        .as_str()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(query)
                }))
}
pub fn history_page(
    kind: &str,
    page: usize,
    page_size: usize,
    source: &str,
    target: &str,
    query: &str,
) -> Result<Value, String> {
    let (a, b) = history_paths(kind)?;
    page_snapshot(
        HistorySnapshot::open(&a, &b)?,
        page,
        page_size,
        source,
        target,
        query,
    )
}
fn page_snapshot(
    mut snapshot: HistorySnapshot,
    page: usize,
    page_size: usize,
    source: &str,
    target: &str,
    query: &str,
) -> Result<Value, String> {
    let size = if [5, 10, 20, 50, 100].contains(&page_size) {
        page_size
    } else {
        20
    };
    let query = query
        .chars()
        .take(200)
        .collect::<String>()
        .trim()
        .to_lowercase();
    let mut total: usize = 0;
    snapshot.visit(|r| {
        if history_matches(r, source, target, &query) {
            total += 1
        }
    })?;
    let pages = total.div_ceil(size).max(1);
    let page = page.clamp(1, pages);
    let end = total.saturating_sub((page - 1) * size);
    let start = end.saturating_sub(size);
    let mut items = Vec::with_capacity(size);
    let mut i = 0;
    snapshot.visit(|r| {
        if history_matches(r, source, target, &query) {
            if (start..end).contains(&i) {
                items.push(r.clone())
            }
            i += 1
        }
    })?;
    items.reverse();
    Ok(json!({"items":items,"page":page,"page_size":size,"total":total,"pages":pages}))
}
#[cfg(test)]
fn paginate_history(
    records: &Value,
    page: usize,
    page_size: usize,
    source: &str,
    target: &str,
    query: &str,
) -> Result<Value, String> {
    page_snapshot(
        HistorySnapshot {
            legacy: records.as_array().ok_or("历史记录格式无效")?.clone(),
            journal: None,
            len: 0,
        },
        page,
        page_size,
        source,
        target,
        query,
    )
}
fn append_record(path: &Path, row: &Value) -> Result<(), String> {
    use std::io::{Read, Seek, SeekFrom, Write};
    fs::create_dir_all(path.parent().ok_or("目录无效")?).map_err(|e| e.to_string())?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .read(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    if len > 0 {
        file.seek(SeekFrom::End(-1)).map_err(|e| e.to_string())?;
        let mut byte = [0];
        file.read_exact(&mut byte).map_err(|e| e.to_string())?;
        if byte[0] != b'\n' {
            let mut cursor = len;
            let mut start = 0;
            let mut buffer = [0u8; 4096];
            while cursor > 0 {
                let count = cursor.min(4096) as usize;
                cursor -= count as u64;
                file.seek(SeekFrom::Start(cursor))
                    .map_err(|e| e.to_string())?;
                file.read_exact(&mut buffer[..count])
                    .map_err(|e| e.to_string())?;
                if let Some(n) = buffer[..count].iter().rposition(|b| *b == b'\n') {
                    start = cursor + n as u64 + 1;
                    break;
                }
            }
            file.seek(SeekFrom::Start(start))
                .map_err(|e| e.to_string())?;
            let mut tail = vec![];
            file.read_to_end(&mut tail).map_err(|e| e.to_string())?;
            if serde_json::from_slice::<Value>(&tail).is_ok() {
                file.write_all(b"\n").map_err(|e| e.to_string())?
            } else {
                file.set_len(start).map_err(|e| e.to_string())?
            }
        }
    }
    let mut bytes = serde_json::to_vec(row).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    file.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
    file.write_all(&bytes).map_err(|e| e.to_string())
}
#[cfg(test)]
mod history_page_tests {
    use super::*;
    #[test]
    fn append_history_keeps_legacy_file_and_reads_only_the_requested_page() {
        let dir = std::env::temp_dir().join(format!("paperbridge-history-{}", crate::id()));
        fs::create_dir_all(&dir).unwrap();
        let legacy = dir.join("history.json");
        let journal = dir.join("history.jsonl");
        let old = json!((0..20)
            .map(|i| json!({"text":i.to_string()}))
            .collect::<Vec<_>>());
        atomic(&legacy, &old).unwrap();
        let original = fs::read(&legacy).unwrap();
        for i in 100..122 {
            append_record(&journal, &json!({"text":i.to_string()})).unwrap()
        }
        assert_eq!(fs::read(&legacy).unwrap(), original);
        let p = page_snapshot(
            HistorySnapshot::open(&legacy, &journal).unwrap(),
            2,
            5,
            "",
            "",
            "",
        )
        .unwrap();
        assert_eq!(p["total"], 42);
        assert_eq!(p["items"].as_array().unwrap().len(), 5);
        assert_eq!(p["items"][0]["text"], "116");
        fs::write(&journal, b"{\"text\":\"valid\"}\n{\"truncated").unwrap();
        append_record(&journal, &json!({"text":"new\n中文"})).unwrap();
        let p = page_snapshot(
            HistorySnapshot::open(&legacy, &journal).unwrap(),
            1,
            5,
            "",
            "",
            "",
        )
        .unwrap();
        assert_eq!(p["total"], 22);
        assert_eq!(p["items"][0]["text"], "new\n中文");
        fs::remove_file(legacy).unwrap();
        fs::remove_file(journal).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn language_and_keyword_filters_are_intersected_before_pagination() {
        let rows = json!([
            {"original":"neutron one","translated":"中子一","source_language":"en","language":"zh"},
            {"original":"neutron two","translated":"中子二","source_language":"en","target_language":"ja"},
            {"original":"neutron three","translated":"中子三","source_language":"de","language":"zh"},
            {"original":"fission","translated":"裂变","source_language":"en","language":"zh"}
        ]);
        let p = paginate_history(&rows, 99, 5, "en", "zh", "NEUTRON").unwrap();
        assert_eq!(p["total"], 1);
        assert_eq!(p["items"][0]["original"], "neutron one");
        assert_eq!(p["page"], 1);
        let rows = Value::Array((0..127).map(|n| json!({"text":n.to_string()})).collect());
        let p = paginate_history(&rows, 2, 5, "", "", "").unwrap();
        assert_eq!(p["items"].as_array().unwrap().len(), 5);
        assert_eq!(p["items"][0]["text"], "121");
        assert_eq!(p["total"], 127);
        assert_eq!(
            paginate_history(&rows, 1, 100, "en", "", "").unwrap()["total"],
            0
        );
    }
}
pub fn record(kind: &str, mut row: Value) -> Result<(), String> {
    let c = read()?;
    let key = if kind == "copy" {
        "copy_history"
    } else {
        "history"
    };
    if !c[key].as_bool().unwrap_or(false) {
        return Ok(());
    }
    let _g = HISTORY_LOCK.lock().map_err(|_| "历史记录正在使用中")?;
    row["timestamp"] = json!(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
    let (_, journal) = history_paths(kind)?;
    append_record(&journal, &row)
}
pub fn clear_history(kind: &str) -> Result<(), String> {
    let _g = HISTORY_LOCK.lock().map_err(|_| "历史记录正在使用中")?;
    let (legacy, journal) = history_paths(kind)?;
    atomic(&legacy, &json!([]))?;
    fs::write(journal, b"").map_err(|e| e.to_string())
}

pub fn import(value: Value) -> Result<(), String> {
    let object = value.as_object().ok_or("设置文件无效")?;
    let known = defaults();
    let mut next = json!({});
    for (k, v) in object {
        if known.get(k).is_some()
            || [
                "dynamic_interval",
                "close_on_outside_click",
                "remember_result_geometry",
                "remember_main_geometry",
                "ocr_preload",
                "reuse_selection_window",
                "reuse_ocr_window",
                "reuse_dynamic_window",
                "share_translation_window",
                "dynamic_initial_translate",
                "dynamic_pause_inactive",
                "dynamic_separate_window",
                "dynamic_show_toolbar",
                "hide_on_quick_actions",
                "freeze_screen_on_ocr",
                "dim_screen_during_ocr",
            ]
            .contains(&k.as_str())
        {
            if k == "api_providers" {
                continue;
            }
            next[k] = v.clone();
        }
    }
    let profiles = object.get("api_providers").and_then(Value::as_object);
    if let Some(profiles) = profiles {
        for (id, p) in profiles {
            crate::providers::clean_profile(id, p)?;
        }
    }
    if let Some(profiles) = profiles {
        next["api_providers"] = json!(profiles);
    }
    if !object.get("api_presets").is_some_and(Value::is_array) {
        let mut migrated = value.clone();
        crate::api_presets::migrate(&mut migrated);
        next["api_presets"] = migrated["api_presets"].clone();
        for key in ["translator_engine", "ocr_engine"] {
            if object.contains_key(key) {
                next[key] = migrated[key].clone();
            }
        }
    }
    save(next)
}
