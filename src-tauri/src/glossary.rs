//! Local termbases and user-confirmed translation memory. Machine output is never learned implicitly.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex},
    time::SystemTime,
};
use tauri::Emitter;
#[path = "glossary_files.rs"]
mod files;

#[derive(Clone, Serialize, Deserialize)]
pub struct Term {
    pub id: String,
    pub source: String,
    pub target: String,
    pub source_language: String,
    pub target_language: String,
    #[serde(default)]
    pub group: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default = "yes")]
    pub whole_word: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Memory {
    pub id: String,
    pub source: String,
    pub translated: String,
    pub source_language: String,
    pub target_language: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub confirmations: u64,
}
fn yes() -> bool {
    true
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub version: u32,
    pub revision: u64,
    pub enabled: bool,
    pub use_memory: bool,
    pub learn_edits: bool,
    pub active_group: String,
    pub groups: Vec<String>,
    pub installed_libraries: Vec<String>,
    pub folder_initialized: bool,
    pub folder_directory: String,
    pub folder_sources: std::collections::BTreeMap<String, files::Source>,
    pub terms: Vec<Term>,
    pub memories: Vec<Memory>,
}
impl Default for Store {
    fn default() -> Self {
        Self {
            version: 1,
            revision: 0,
            enabled: true,
            use_memory: true,
            learn_edits: false,
            active_group: String::new(),
            groups: vec![],
            installed_libraries: vec![],
            folder_initialized: false,
            folder_directory: String::new(),
            folder_sources: Default::default(),
            terms: vec![],
            memories: vec![],
        }
    }
}
type Cached = (PathBuf, Option<SystemTime>, Arc<Store>);
static CACHE: LazyLock<Mutex<Option<Cached>>> = LazyLock::new(|| Mutex::new(None));
static WRITE: Mutex<()> = Mutex::new(());
fn path() -> Result<PathBuf, String> {
    Ok(crate::root()?.join("data/terminology.json"))
}
fn read() -> Result<Arc<Store>, String> {
    let path = path()?;
    let modified = path.metadata().ok().and_then(|m| m.modified().ok());
    let mut cache = CACHE.lock().map_err(|_| "词库状态锁定")?;
    if let Some((old_path, old_time, store)) = cache.as_ref() {
        if *old_path == path && *old_time == modified {
            return Ok(store.clone());
        }
    }
    let mut store = if path.exists() {
        serde_json::from_slice::<Store>(&fs::read(&path).map_err(|e| e.to_string())?)
            .map_err(|_| "词库文件格式无效")?
    } else {
        Store::default()
    };
    normalize_groups(&mut store);
    let store = Arc::new(store);
    *cache = Some((path, modified, store.clone()));
    Ok(store)
}
fn persist(mut store: Store) -> Result<Arc<Store>, String> {
    normalize_groups(&mut store);
    store.revision = store.revision.saturating_add(1);
    let path = path()?;
    crate::config::atomic_serializable(&path, &store)?;
    let store = Arc::new(store);
    *CACHE.lock().map_err(|_| "词库状态锁定")? = Some((
        path.clone(),
        path.metadata().ok().and_then(|m| m.modified().ok()),
        store.clone(),
    ));
    if let Some(app) = crate::system::APP.get() {
        let _ = app.emit("glossary-changed", preferences(&store));
    }
    Ok(store)
}
fn write(store: Store) -> Result<Value, String> {
    serde_json::to_value(persist(store)?.as_ref()).map_err(|e| e.to_string())
}
fn page_from(store: &Store, query: &Value) -> Value {
    let memory = query["mode"] == "memories";
    let size = query["page_size"]
        .as_u64()
        .filter(|s| [5, 10, 20, 50, 100].contains(s))
        .unwrap_or(20) as usize;
    let source = query["source"].as_str().unwrap_or("");
    let target = query["target"].as_str().unwrap_or("");
    let q = query["query"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(200)
        .collect::<String>()
        .trim()
        .to_lowercase();
    let matches = |from: &str, to: &str, original: &str, translated: &str, group: &str| {
        store.active_group != "__none__"
            && (store.active_group == "*"
                || group == store.active_group
                || !store.active_group.is_empty() && group.is_empty())
            && (source.is_empty() || source == from)
            && (target.is_empty() || target == to)
            && (q.is_empty()
                || [original, translated, group]
                    .iter()
                    .any(|v| v.to_lowercase().contains(&q)))
    };
    let ids: Vec<usize> = if memory {
        store
            .memories
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, v)| {
                matches(
                    &v.source_language,
                    &v.target_language,
                    &v.source,
                    &v.translated,
                    &v.group,
                )
            })
            .map(|(i, _)| i)
            .collect()
    } else {
        store
            .terms
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, v)| {
                matches(
                    &v.source_language,
                    &v.target_language,
                    &v.source,
                    &v.target,
                    &v.group,
                )
            })
            .map(|(i, _)| i)
            .collect()
    };
    let total = ids.len();
    let pages = total.div_ceil(size).max(1);
    let page = (query["page"].as_u64().unwrap_or(1) as usize).clamp(1, pages);
    let rows: Vec<Value> = ids
        .into_iter()
        .skip((page - 1) * size)
        .take(size)
        .map(|i| {
            if memory {
                serde_json::to_value(&store.memories[i]).unwrap()
            } else {
                serde_json::to_value(&store.terms[i]).unwrap()
            }
        })
        .collect();
    let mut out = preferences(store);
    out["folder_directory"] = json!(store.folder_directory);
    out["page_data"] = json!({"page":page,"pages":pages,"page_size":size,"total":total});
    out["terms"] = if memory { json!([]) } else { json!(&rows) };
    out["memories"] = if memory { json!(rows) } else { json!([]) };
    out["folder_sources"] = json!(store
        .folder_sources
        .iter()
        .filter(|(_, s)| !s.error.is_empty())
        .map(|(name, s)| (name, json!({"error":s.error})))
        .collect::<std::collections::BTreeMap<_, _>>());
    out
}
fn normalize_groups(store: &mut Store) {
    let mut groups = store.groups.clone();
    groups.extend(store.terms.iter().map(|t| t.group.clone()));
    groups.extend(store.memories.iter().map(|t| t.group.clone()));
    groups.retain(|g| !g.is_empty() && g != "*");
    groups.sort();
    groups.dedup();
    store.groups = groups;
}
fn domain_action(store: &mut Store, action: &str, value: &Value) -> Result<(), String> {
    normalize_groups(store);
    let name = group(value["name"].as_str().unwrap_or(""))?;
    if name.is_empty() || ["*", "__none__", "__default__"].contains(&name.as_str()) {
        return Err("请选择一个自定义词库".into());
    }
    match action {
        "add_group" => {
            if ["通用词库", "全部词库", "不使用词库"].contains(&name.as_str()) {
                return Err("词库名称不能为空或使用保留名称".into());
            }
            if store.groups.contains(&name) {
                return Err("词库名称已存在".into());
            }
            store.groups.push(name.clone());
            store.active_group = name;
        }
        "rename_group" => {
            let next = group(value["new_name"].as_str().unwrap_or(""))?;
            if next.is_empty()
                || [
                    "*",
                    "__none__",
                    "__default__",
                    "通用词库",
                    "全部词库",
                    "不使用词库",
                ]
                .contains(&next.as_str())
            {
                return Err("词库名称不能为空或使用保留名称".into());
            }
            if next != name && store.groups.contains(&next) {
                return Err("词库名称已存在".into());
            }
            if !store.groups.contains(&name) {
                return Err("词库不存在，请刷新后重试".into());
            }
            for g in &mut store.groups {
                if *g == name {
                    *g = next.clone();
                }
            }
            for t in &mut store.terms {
                if t.group == name {
                    t.group = next.clone();
                }
            }
            for m in &mut store.memories {
                if m.group == name {
                    m.group = next.clone();
                }
            }
            if store.active_group == name {
                store.active_group = next;
            }
        }
        "delete_group" => {
            store.groups.retain(|g| *g != name);
            for t in &mut store.terms {
                if t.group == name {
                    t.group.clear();
                }
            }
            for m in &mut store.memories {
                if m.group == name {
                    m.group.clear();
                }
            }
            if store.active_group == name {
                store.active_group.clear();
            }
        }
        _ => return Err("词库操作无效".into()),
    }
    Ok(())
}
fn install_nuclear(store: &mut Store) -> Result<usize, String> {
    let pairs: Vec<(String, String)> =
        serde_json::from_str(include_str!("nuclear-terms.json")).map_err(|e| e.to_string())?;
    let mut count = 0;
    for (source, target) in pairs {
        for (from, to, a, b) in [
            ("en", "zh", &source, &target),
            ("zh", "en", &target, &source),
        ] {
            // Existing choices and user corrections always win over seed entries.
            if store.terms.iter().any(|t| {
                t.group == "核物理"
                    && t.source_language == from
                    && t.target_language == to
                    && t.source.to_lowercase() == a.to_lowercase()
            }) {
                continue;
            }
            put_term(
                store,
                Term {
                    id: String::new(),
                    source: a.clone(),
                    target: b.clone(),
                    source_language: from.into(),
                    target_language: to.into(),
                    group: "核物理".into(),
                    enabled: true,
                    whole_word: true,
                    case_sensitive: false,
                },
            )?;
            count += 1;
        }
    }
    if !store
        .installed_libraries
        .iter()
        .any(|x| x == "nuclear-physics-v1")
    {
        store.installed_libraries.push("nuclear-physics-v1".into());
    }
    normalize_groups(store);
    if store.active_group.is_empty() {
        store.active_group = "核物理".into();
    }
    Ok(count)
}
pub fn prepare_folder() -> Result<(), String> {
    files::initialize()?;
    files::watch();
    Ok(())
}
pub fn select_folder(path: Option<PathBuf>) -> Result<Value, String> {
    files::select_directory(path)
}
pub fn active_library(library: Option<&str>) -> Result<String, String> {
    Ok(library
        .filter(|s| *s != "__default__")
        .map(str::to_owned)
        .unwrap_or_else(|| read().map(|s| s.active_group.clone()).unwrap_or_default()))
}
fn preferences(s: &Store) -> Value {
    json!({"enabled":s.enabled,"use_memory":s.use_memory,"learn_edits":s.learn_edits,"active_group":s.active_group,"terms_count":s.terms.len(),"memory_count":s.memories.len(),"revision":s.revision,"groups":s.groups,"folder_errors":s.folder_sources.iter().filter(|(_,v)|!v.error.is_empty()).map(|(file,v)|json!({"file":file,"message":v.error})).collect::<Vec<_>>()})
}
fn check_languages(source: &str, target: &str) -> Result<(), String> {
    if source == target
        || source == "auto"
        || !crate::providers::language_exists(source)
        || !crate::providers::language_exists(target)
    {
        return Err("请先选择明确且不同的翻译语言".into());
    }
    Ok(())
}
fn clean(value: &str, max: usize) -> Result<String, String> {
    let text = value.trim();
    if text.is_empty() || text.chars().count() > max || text.contains('\0') {
        return Err("词库内容为空或超过长度限制".into());
    }
    Ok(text.into())
}
fn group(value: &str) -> Result<String, String> {
    if value.chars().count() > 60 || value.contains(['\n', '\r', '\0']) {
        return Err("词库名称应为单行且不超过 60 个字符".into());
    }
    Ok(value.trim().into())
}
fn canonical(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn in_group(item: &str, active: &str) -> bool {
    item.is_empty() || active == "*" || item == active
}
#[cfg(test)]
fn term_matches(text: &str, term: &Term) -> bool {
    term_matches_prepared(text, &text.to_lowercase(), term)
}
fn term_matches_prepared(text: &str, folded_text: &str, term: &Term) -> bool {
    let folded_term = (!term.case_sensitive).then(|| term.source.to_lowercase());
    let (text, word) = if term.case_sensitive {
        (text, term.source.as_str())
    } else {
        (folded_text, folded_term.as_deref().unwrap())
    };
    // CJK scripts do not normally separate words with spaces. Enforce boundaries
    // only on word-like edges, preserving matches inside continuous CJK text.
    let word_edge = |c: char| {
        (c.is_alphanumeric() || c == '_')
            && !matches!(c as u32, 0x2e80..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0x20000..=0x3134f)
    };
    let left = word.chars().next().is_some_and(word_edge);
    let right = word.chars().next_back().is_some_and(word_edge);
    text.match_indices(word).any(|(at, _)| {
        !term.whole_word
            || ((!left || !text[..at].chars().next_back().is_some_and(word_edge))
                && (!right
                    || !text[at + word.len()..]
                        .chars()
                        .next()
                        .is_some_and(word_edge)))
    })
}
pub struct Context {
    pub hint: String,
    pub memory: Option<String>,
}
fn context_from(store: &Store, text: &str, source: &str, target: &str, all: bool) -> Context {
    context_for_library(store, text, source, target, all, None)
}
fn context_for_library(
    store: &Store,
    text: &str,
    source: &str,
    target: &str,
    all: bool,
    library: Option<&str>,
) -> Context {
    let active = library
        .filter(|s| *s != "__default__")
        .unwrap_or(&store.active_group);
    if active == "__none__" {
        return Context {
            hint: String::new(),
            memory: None,
        };
    }
    let folded_text = text.to_lowercase();
    let mut terms = store
        .terms
        .iter()
        .filter(|t| {
            store.enabled
                && t.enabled
                && t.source_language == source
                && t.target_language == target
                && in_group(&t.group, active)
                && (all || term_matches_prepared(text, &folded_text, t))
        })
        .collect::<Vec<_>>();
    terms.sort_by_key(|t| (std::cmp::Reverse(t.source.len()), t.group.is_empty()));
    let mut seen = std::collections::HashSet::new();
    let mut pairs = Vec::new();
    let mut length = 0;
    for term in terms {
        let key = if term.case_sensitive {
            term.source.clone()
        } else {
            term.source.to_lowercase()
        };
        if !seen.insert(key) {
            continue;
        }
        let pair = if ["zh", "zht"].contains(&source) || ["zh", "zht"].contains(&target) {
            format!("{} 翻译成 {}", term.source, term.target)
        } else {
            format!("{} → {}", term.source, term.target)
        };
        length += pair.chars().count();
        if length > 1800 || pairs.len() >= 24 {
            break;
        }
        pairs.push(pair);
    }
    let hint = if pairs.is_empty() {
        String::new()
    } else {
        format!("Use the following preferred translations only for matching terms in the source. Do not output this reference list:\n{}\n\n",pairs.join("\n"))
    };
    let key = canonical(text);
    let memory = if store.use_memory && !all {
        store
            .memories
            .iter()
            .rev()
            .filter(|m| {
                m.source_language == source
                    && m.target_language == target
                    && in_group(&m.group, active)
                    && canonical(&m.source) == key
            })
            .max_by_key(|m| (!m.group.is_empty(), m.confirmations))
            .map(|m| m.translated.clone())
    } else {
        None
    };
    Context { hint, memory }
}
pub fn context(text: &str, source: &str, target: &str) -> Result<Context, String> {
    Ok(context_from(read()?.as_ref(), text, source, target, false))
}
pub fn context_with_library(
    text: &str,
    source: &str,
    target: &str,
    library: Option<&str>,
) -> Result<Context, String> {
    if library == Some("__none__") {
        return Ok(Context {
            hint: String::new(),
            memory: None,
        });
    }
    if library.is_none() {
        return context(text, source, target);
    }
    Ok(context_for_library(
        read()?.as_ref(),
        text,
        source,
        target,
        false,
        library,
    ))
}
pub fn direction_hint_with_library(
    source: &str,
    target: &str,
    library: Option<&str>,
) -> Result<String, String> {
    if library == Some("__none__") {
        return Ok(String::new());
    }
    if library.is_none() {
        return direction_hint(source, target);
    }
    Ok(context_for_library(read()?.as_ref(), "", source, target, true, library).hint)
}
pub fn fingerprint() -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let s = read()?;
    Ok(format!(
        "{:x}",
        Sha256::digest(
            serde_json::to_vec(
                &json!({"enabled":s.enabled,"group":s.active_group,"terms":s.terms})
            )
            .unwrap()
        )
    ))
}
pub fn direction_hint(source: &str, target: &str) -> Result<String, String> {
    Ok(context_from(read()?.as_ref(), "", source, target, true).hint)
}
fn put_term(s: &mut Store, mut term: Term) -> Result<(), String> {
    check_languages(&term.source_language, &term.target_language)?;
    term.source = clean(&term.source, 160)?;
    term.target = clean(&term.target, 160)?;
    term.group = group(&term.group)?;
    let found = s.terms.iter().position(|t| {
        (!term.id.is_empty() && t.id == term.id)
            || (t.source_language == term.source_language
                && t.target_language == term.target_language
                && t.group == term.group
                && t.source.to_lowercase() == term.source.to_lowercase())
    });
    if let Some(at) = found {
        term.id = s.terms[at].id.clone();
        s.terms[at] = term;
    } else {
        if s.terms.len() >= 10000 {
            return Err("术语库最多保存 10000 条术语".into());
        }
        term.id = crate::id();
        s.terms.push(term);
    }
    Ok(())
}
fn remember(s: &mut Store, mut memory: Memory) -> Result<(), String> {
    check_languages(&memory.source_language, &memory.target_language)?;
    memory.source = clean(&memory.source, 200000)?;
    memory.translated = clean(&memory.translated, 200000)?;
    memory.group = group(&memory.group)?;
    if let Some(at) = s.memories.iter().position(|m| {
        m.source_language == memory.source_language
            && m.target_language == memory.target_language
            && m.group == memory.group
            && canonical(&m.source) == canonical(&memory.source)
    }) {
        memory.id = s.memories[at].id.clone();
        memory.confirmations = s.memories[at].confirmations.saturating_add(1);
        s.memories[at] = memory;
    } else {
        if s.memories.len() >= 5000 {
            return Err("翻译记忆最多保存 5000 条，请先导出或清理".into());
        }
        memory.id = crate::id();
        memory.confirmations = 1;
        s.memories.push(memory);
    }
    Ok(())
}
// Quoted CSV/TSV, including multiline fields and doubled quote escaping.
fn delimited(text: &str, separator: char) -> Result<Vec<Vec<String>>, String> {
    let mut rows = vec![];
    let mut row = vec![];
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted => {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            }
            '"' if cell.is_empty() => quoted = true,
            c if c == separator && !quoted => row.push(std::mem::take(&mut cell)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                if row.iter().any(|v| !v.trim().is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            '\r' if !quoted => {}
            c => cell.push(c),
        }
    }
    if quoted {
        return Err("导入文件包含未闭合的引号".into());
    }
    row.push(cell);
    if row.iter().any(|v| !v.trim().is_empty()) {
        rows.push(row);
    }
    Ok(rows)
}
fn quote(value: &str, separator: char) -> String {
    if value.contains([separator, '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.into()
    }
}
fn export_terms(s: &Store, separator: char) -> String {
    let mut rows = vec![vec![
        "source".into(),
        "target".into(),
        "source_language".into(),
        "target_language".into(),
        "group".into(),
        "case_sensitive".into(),
        "whole_word".into(),
        "enabled".into(),
    ]];
    rows.extend(s.terms.iter().map(|t| {
        vec![
            t.source.clone(),
            t.target.clone(),
            t.source_language.clone(),
            t.target_language.clone(),
            t.group.clone(),
            t.case_sensitive.to_string(),
            t.whole_word.to_string(),
            t.enabled.to_string(),
        ]
    }));
    rows.into_iter()
        .map(|r| {
            r.into_iter()
                .map(|v| quote(&v, separator))
                .collect::<Vec<_>>()
                .join(&separator.to_string())
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}
fn import_terms(
    s: &mut Store,
    text: &str,
    separator: char,
    defaults: &Value,
) -> Result<usize, String> {
    let mut rows = delimited(text, separator)?;
    if rows.first().is_some_and(|r| {
        r.first().is_some_and(|v| v == "source" || v == "原文")
            && r.get(1).is_some_and(|v| v == "target" || v == "译文")
    }) {
        rows.remove(0);
    }
    let count = rows.len();
    if count > 10000 {
        return Err("术语库最多保存 10000 条术语".into());
    }
    for row in rows {
        if row.len() < 2 {
            return Err("术语文件每行至少需要原文和译文两列".into());
        }
        let field = |n: usize, key: &str, fallback: &str| {
            row.get(n)
                .filter(|v| !v.is_empty())
                .map(String::as_str)
                .unwrap_or_else(|| defaults[key].as_str().unwrap_or(fallback))
                .to_owned()
        };
        put_term(
            s,
            Term {
                id: String::new(),
                source: row[0].clone(),
                target: row[1].clone(),
                source_language: field(2, "source_language", "en"),
                target_language: field(3, "target_language", "zh"),
                group: field(4, "group", ""),
                case_sensitive: row.get(5).is_some_and(|v| v == "true"),
                whole_word: row.get(6).is_none_or(|v| v != "false"),
                enabled: row.get(7).is_none_or(|v| v != "false"),
            },
        )?;
    }
    Ok(count)
}
fn export_memory(s: &Store) -> String {
    let escape = |text: &str| html_escape::encode_text(text).into_owned();
    let language = |code: &str| match code {
        "zh" => "zh-Hans".to_owned(),
        "zht" => "zh-Hant".to_owned(),
        _ => code.to_owned(),
    };
    let mut xml=String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><tmx version=\"1.4\"><header creationtool=\"PaperBridge\" creationtoolversion=\"0.1\" segtype=\"sentence\" o-tmf=\"PaperBridge\" adminlang=\"en\" srclang=\"*all*\" datatype=\"PlainText\"/><body>");
    for m in &s.memories {
        xml.push_str(&format!("<tu><tuv xml:lang=\"{}\"><seg>{}</seg></tuv><tuv xml:lang=\"{}\"><seg>{}</seg></tuv></tu>",language(&m.source_language),escape(&m.source),language(&m.target_language),escape(&m.translated)));
    }
    xml.push_str("</body></tmx>");
    xml
}
#[tauri::command]
pub async fn glossary_action(action: String, value: Option<Value>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let value = value.unwrap_or(json!({}));
        if action == "open_directory" {
            return files::open();
        }
        if action == "choose_directory" {
            let current = files::directory()?;
            let Some(path) = rfd::FileDialog::new()
                .set_title(crate::localization::text("选择词库文件夹"))
                .set_directory(&current)
                .pick_folder()
            else {
                return Ok(Value::Null);
            };
            return files::select_directory(Some(path));
        }
        if action == "reset_directory" {
            return files::select_directory(None);
        }
        if action == "directory_info" {
            return files::info();
        }
        files::sync()?;
        if action == "page" {
            return Ok(page_from(read()?.as_ref(), &value));
        }
        // Read-only queries share the immutable snapshot and never clone the term lists.
        if action == "preferences" {
            return Ok(preferences(read()?.as_ref()));
        }
        if action == "state" {
            return serde_json::to_value(read()?.as_ref()).map_err(|e| e.to_string());
        }
        let _guard = WRITE.lock().map_err(|_| "词库状态锁定")?;
        let mut store = (*read()?).clone();
        let mut correction: Option<Memory> = None;
        match action.as_str() {
            "settings" => {
                for key in ["enabled", "use_memory", "learn_edits"] {
                    if value[key].is_boolean() {
                        match key {
                            "enabled" => store.enabled = value[key].as_bool().unwrap(),
                            "use_memory" => store.use_memory = value[key].as_bool().unwrap(),
                            _ => store.learn_edits = value[key].as_bool().unwrap(),
                        }
                    }
                }
                if let Some(v) = value["active_group"].as_str() {
                    store.active_group = group(v)?;
                }
            }
            "add_group" | "rename_group" | "delete_group" => {
                domain_action(&mut store, &action, &value)?
            }
            "install_nuclear" => {
                install_nuclear(&mut store)?;
            }
            "save_term" => {
                let mut v = value.clone();
                if v["id"].is_null() {
                    v["id"] = json!("");
                }
                put_term(
                    &mut store,
                    serde_json::from_value(v).map_err(|_| "术语格式无效")?,
                )?;
            }
            "remember" => {
                let mut v = value.clone();
                v["id"] = json!("");
                if v["group"].is_null() {
                    v["group"] = json!(if ["*", "__none__", "__default__"]
                        .contains(&store.active_group.as_str())
                    {
                        ""
                    } else {
                        &store.active_group
                    });
                }
                remember(
                    &mut store,
                    serde_json::from_value(v).map_err(|_| "翻译记忆格式无效")?,
                )?;
                correction = store
                    .memories
                    .iter()
                    .find(|m| {
                        canonical(&m.source) == canonical(value["source"].as_str().unwrap_or(""))
                            && m.source_language == value["source_language"].as_str().unwrap_or("")
                            && m.target_language == value["target_language"].as_str().unwrap_or("")
                            && m.group
                                == value["group"].as_str().unwrap_or_else(|| {
                                    if ["*", "__none__", "__default__"]
                                        .contains(&store.active_group.as_str())
                                    {
                                        ""
                                    } else {
                                        &store.active_group
                                    }
                                })
                    })
                    .cloned();
            }
            "remove_term" => store
                .terms
                .retain(|t| Some(t.id.as_str()) != value["id"].as_str()),
            "remove_memory" => store
                .memories
                .retain(|m| Some(m.id.as_str()) != value["id"].as_str()),
            "import" => {
                let Some(path) = rfd::FileDialog::new()
                    .add_filter(
                        crate::localization::text("词库文件"),
                        &["tsv", "csv", "json"],
                    )
                    .pick_file()
                else {
                    return Err("已取消".into());
                };
                if path.metadata().map_err(|e| e.to_string())?.len() > 20 * 1024 * 1024 {
                    return Err("词库导入文件不能超过 20 MB".into());
                }
                let text = fs::read_to_string(&path).map_err(|_| "请使用 UTF-8 编码的词库文件")?;
                if path.extension().is_some_and(|x| x == "json") {
                    let imported: Store = serde_json::from_str(text.trim_start_matches('\u{feff}'))
                        .map_err(|_| "词库文件格式无效")?;
                    store.groups.extend(imported.groups);
                    for mut term in imported.terms {
                        term.id.clear();
                        put_term(&mut store, term)?;
                    }
                    for memory in imported.memories {
                        remember(&mut store, memory)?;
                    }
                } else {
                    import_terms(
                        &mut store,
                        &text,
                        if path.extension().is_some_and(|x| x == "csv") {
                            ','
                        } else {
                            '\t'
                        },
                        &value,
                    )?;
                }
            }
            "export" => {
                let kind = value["format"].as_str().unwrap_or("json");
                let (name, text) = match kind {
                    "tsv" => ("PaperBridge-terms.tsv", export_terms(&store, '\t')),
                    "csv" => ("PaperBridge-terms.csv", export_terms(&store, ',')),
                    "tmx" => ("PaperBridge-memory.tmx", export_memory(&store)),
                    _ => (
                        "PaperBridge-terminology.json",
                        serde_json::to_string_pretty(&store).unwrap(),
                    ),
                };
                let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() else {
                    return Err("已取消".into());
                };
                fs::write(&path, text).map_err(|e| e.to_string())?;
                return Ok(json!({"path":path}));
            }
            _ => return Err("词库操作无效".into()),
        }
        let result = if let Some(query) = value.get("_page") {
            let saved = persist(store)?;
            page_from(&saved, query)
        } else {
            write(store)?
        };
        if let Some(m) = correction {
            crate::translation_context::revise(
                &m.source,
                &m.translated,
                &m.source_language,
                &m.target_language,
                &m.group,
            );
        }
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_term_pages_return_a_bounded_slice_with_intersected_filters() {
        let mut s = Store::default();
        s.active_group = "*".into();
        for i in 0..10000 {
            s.terms.push(Term {
                id: i.to_string(),
                source: format!("neutron {i}"),
                target: format!("中子 {i}"),
                source_language: if i % 2 == 0 { "en" } else { "de" }.into(),
                target_language: "zh".into(),
                group: "physics".into(),
                enabled: true,
                case_sensitive: false,
                whole_word: true,
            })
        }
        let p = page_from(
            &s,
            &json!({"page":2,"page_size":5,"source":"en","target":"zh","query":"neutron"}),
        );
        assert_eq!(p["page_data"]["total"], 5000);
        assert_eq!(p["terms"].as_array().unwrap().len(), 5);
        assert_eq!(p["terms"][0]["source"], "neutron 9988");
        assert!(serde_json::to_vec(&p).unwrap().len() < 4000);
        s.active_group = "__none__".into();
        assert_eq!(page_from(&s, &json!({}))["page_data"]["total"], 0);
    }
    fn term(source: &str, target: &str) -> Term {
        Term {
            id: String::new(),
            source: source.into(),
            target: target.into(),
            source_language: "en".into(),
            target_language: "zh".into(),
            group: String::new(),
            enabled: true,
            case_sensitive: false,
            whole_word: true,
        }
    }
    #[test]
    fn terms_match_direction_boundary_and_domain() {
        let mut s = Store::default();
        put_term(&mut s, term("ion", "离子")).unwrap();
        assert!(context_from(&s, "fission", "en", "zh", false)
            .hint
            .is_empty());
        assert!(context_from(&s, "ION energy", "en", "zh", false)
            .hint
            .contains("离子"));
        assert!(context_from(&s, "ion", "zh", "en", false).hint.is_empty());
        s.terms[0].group = "physics".into();
        assert!(context_from(&s, "ion", "en", "zh", false).hint.is_empty());
        s.active_group = "physics".into();
        assert!(!context_from(&s, "ion", "en", "zh", false).hint.is_empty());
    }
    #[test]
    fn memory_requires_confirmation_and_respects_direction() {
        let mut s = Store::default();
        assert!(context_from(&s, "A test.", "en", "zh", false)
            .memory
            .is_none());
        remember(
            &mut s,
            Memory {
                id: String::new(),
                source: "A  test.".into(),
                translated: "经过确认的测试。".into(),
                source_language: "en".into(),
                target_language: "zh".into(),
                group: String::new(),
                confirmations: 0,
            },
        )
        .unwrap();
        assert_eq!(
            context_from(&s, "A\ntest.", "en", "zh", false)
                .memory
                .as_deref(),
            Some("经过确认的测试。")
        );
        assert!(context_from(&s, "A test.", "zh", "en", false)
            .memory
            .is_none());
    }
    #[test]
    fn import_roundtrip_handles_quotes_tabs_and_newlines() {
        let mut s = Store::default();
        put_term(&mut s, term("energy, surface", "势能\"面")).unwrap();
        for separator in [',', '\t'] {
            let data = export_terms(&s, separator);
            let mut other = Store::default();
            assert_eq!(
                import_terms(&mut other, &data, separator, &json!({})).unwrap(),
                1
            );
            assert_eq!(other.terms[0].target, "势能\"面");
        }
        assert!(delimited("\"unclosed", ',').is_err());
    }
    #[test]
    fn cjk_terms_match_without_spaces_but_latin_terms_keep_boundaries() {
        assert!(term_matches("研究核裂变现象", &term("核裂变", "fission")));
        assert!(term_matches(
            "量子力学の研究",
            &term("量子力学", "quantum mechanics")
        ));
        assert!(term_matches("T细胞的变化", &term("T细胞", "T cell")));
        assert!(!term_matches("fission reaction", &term("ion", "离子")));
    }
    #[test]
    fn manual_corrections_replace_memory_and_preferences_control_reuse() {
        let mut s = Store::default();
        let make = |translated: &str| Memory {
            id: String::new(),
            source: "Hello world.".into(),
            translated: translated.into(),
            source_language: "en".into(),
            target_language: "zh".into(),
            group: "physics".into(),
            confirmations: 0,
        };
        remember(&mut s, make("第一版")).unwrap();
        remember(&mut s, make("修订版 & <test>")).unwrap();
        assert_eq!(s.memories.len(), 1);
        assert_eq!(s.memories[0].confirmations, 2);
        assert!(context_from(&s, "Hello world.", "en", "zh", false)
            .memory
            .is_none());
        s.active_group = "physics".into();
        assert_eq!(
            context_from(&s, "Hello world.", "en", "zh", false)
                .memory
                .as_deref(),
            Some("修订版 & <test>")
        );
        s.use_memory = false;
        assert!(context_from(&s, "Hello world.", "en", "zh", false)
            .memory
            .is_none());
        let xml = export_memory(&s);
        assert!(xml.contains("zh-Hans"));
        assert!(xml.contains("&amp; &lt;test&gt;"));
    }
    #[test]
    fn domain_lifecycle_preserves_entries_and_library_install_preserves_edits() {
        let mut s = Store::default();
        domain_action(&mut s, "add_group", &json!({"name":"physics"})).unwrap();
        assert_eq!(s.active_group, "physics");
        assert!(domain_action(&mut s, "add_group", &json!({"name":"physics"})).is_err());
        let mut t = term("fission", "用户选择的裂变译法");
        t.group = "核物理".into();
        put_term(&mut s, t).unwrap();
        assert!(install_nuclear(&mut s).unwrap() > 200);
        let count = s.terms.len();
        assert_eq!(install_nuclear(&mut s).unwrap(), 0);
        assert_eq!(s.terms.len(), count);
        assert!(s
            .terms
            .iter()
            .any(|t| t.source == "fission" && t.target == "用户选择的裂变译法"));
        s.active_group = "核物理".into();
        domain_action(
            &mut s,
            "rename_group",
            &json!({"name":"核物理","new_name":"Nuclear"}),
        )
        .unwrap();
        assert_eq!(s.active_group, "Nuclear");
        assert!(s.terms.iter().all(|t| t.group == "Nuclear"));
        domain_action(&mut s, "delete_group", &json!({"name":"Nuclear"})).unwrap();
        assert!(s.active_group.is_empty());
        assert_eq!(s.terms.len(), count);
        assert!(s.terms.iter().all(|t| t.group.is_empty()));
        assert!(s
            .installed_libraries
            .iter()
            .any(|x| x == "nuclear-physics-v1"));
    }
    #[test]
    fn window_library_override_and_none_keep_global_preferences_unchanged() {
        let mut s = Store::default();
        let mut t = term("fission", "核裂变");
        t.group = "Nuclear".into();
        put_term(&mut s, t).unwrap();
        assert!(context_for_library(&s, "fission", "en", "zh", false, None)
            .hint
            .is_empty());
        assert!(
            !context_for_library(&s, "fission", "en", "zh", false, Some("Nuclear"))
                .hint
                .is_empty()
        );
        assert!(s.active_group.is_empty());
        s.active_group = "Nuclear".into();
        assert!(
            context_for_library(&s, "fission", "en", "zh", false, Some("__none__"))
                .hint
                .is_empty()
        );
        assert!(
            !context_for_library(&s, "fission", "en", "zh", false, Some("__default__"))
                .hint
                .is_empty()
        );
        assert_eq!(s.active_group, "Nuclear");
    }
    #[test]
    fn terms_do_not_expand_unbounded_prompts() {
        let mut s = Store::default();
        for n in 0..100 {
            put_term(&mut s, term(&format!("term{n}"), "词条")).unwrap();
        }
        let c = context_from(&s, "", "en", "zh", true);
        assert!(c.hint.len() < 5000);
        assert!(c.hint.lines().count() <= 28);
    }
}
