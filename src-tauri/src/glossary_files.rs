//! Folder files are indexed off the UI thread. Unchanged files are never reparsed.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, UNIX_EPOCH},
};
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Source {
    pub stamp: String,
    pub group: String,
    pub owned: BTreeMap<String, String>,
    pub created_group: bool,
    pub error: String,
}
fn default_directory() -> Result<PathBuf, String> {
    Ok(crate::root()?.join("data").join("termbases"))
}
fn directory_for(store: &Store) -> Result<PathBuf, String> {
    if store.folder_directory.is_empty() {
        default_directory()
    } else {
        Ok(PathBuf::from(&store.folder_directory))
    }
}
pub fn directory() -> Result<PathBuf, String> {
    directory_for(read()?.as_ref())
}
pub fn info() -> Result<Value, String> {
    let store = read()?;
    Ok(
        json!({"path":directory_for(&store)?,"default_path":default_directory()?,"is_default":store.folder_directory.is_empty(),"formats":["json","csv","tsv"]}),
    )
}
pub fn select_directory(path: Option<PathBuf>) -> Result<Value, String> {
    let default = default_directory()?;
    let dir = path.unwrap_or_else(|| default.clone());
    if !dir.is_absolute() {
        return Err("请选择有效的词库文件夹".into());
    }
    fs::create_dir_all(&dir).map_err(|e| format!("无法访问词库文件夹：{e}"))?;
    fs::read_dir(&dir).map_err(|e| format!("无法访问词库文件夹：{e}"))?;
    let dir = fs::canonicalize(dir).map_err(|e| e.to_string())?;
    let _guard = WRITE.lock().map_err(|_| "词库状态锁定")?;
    let mut store = (*read()?).clone();
    let current = directory_for(&store)?;
    if fs::canonicalize(current).ok().as_ref() == Some(&dir) {
        return info();
    }
    // Changing the watched directory never moves or deletes the user's files.
    // Only unchanged file-owned rows leave the index; manual edits remain local.
    for receipt in std::mem::take(&mut store.folder_sources).into_values() {
        detach(&mut store, &receipt);
    }
    store.folder_directory = if fs::canonicalize(&default).ok().as_ref() == Some(&dir) {
        String::new()
    } else {
        display_path(&dir)
    };
    scan(&mut store, &dir)?;
    persist(store)?;
    info()
}
fn display_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{unc}");
        }
        return path
            .strip_prefix(r"\\?\")
            .unwrap_or(&path)
            .replace('/', "\\");
    }
    #[cfg(not(windows))]
    path.into_owned()
}
fn signature(t: &Term) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(t).unwrap()))
}
fn key(t: &Term) -> (String, String, String, String) {
    (
        t.group.clone(),
        t.source_language.clone(),
        t.target_language.clone(),
        t.source.to_lowercase(),
    )
}
fn detach(store: &mut Store, old: &Source) {
    store
        .terms
        .retain(|t| old.owned.get(&t.id).is_none_or(|sig| signature(t) != *sig));
    if old.created_group
        && !store.terms.iter().any(|t| t.group == old.group)
        && !store.memories.iter().any(|m| m.group == old.group)
    {
        store.groups.retain(|g| g != &old.group);
    }
}
fn parse(path: &Path, text: &str) -> Result<(String, Vec<Term>), String> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("词库文件名无效")?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mut name = stem.to_string();
    let mut entries = vec![];
    if ext == "json" {
        let doc: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|_| "词库文件格式无效")?;
        if let Some(n) = doc["name"].as_str() {
            name = n.to_owned();
        }
        let rows = doc
            .as_array()
            .or_else(|| doc["terms"].as_array())
            .ok_or("JSON 词库需要 terms 列表")?;
        if rows.len() > 10000 {
            return Err("术语库最多保存 10000 条术语".into());
        }
        for row in rows {
            let source = row["source"]
                .as_str()
                .or_else(|| row.get(0).and_then(Value::as_str))
                .ok_or("术语格式无效")?;
            let target = row["target"]
                .as_str()
                .or_else(|| row.get(1).and_then(Value::as_str))
                .ok_or("术语格式无效")?;
            entries.push(Term {
                id: String::new(),
                source: source.into(),
                target: target.into(),
                source_language: row["source_language"]
                    .as_str()
                    .or(doc["source_language"].as_str())
                    .unwrap_or("en")
                    .into(),
                target_language: row["target_language"]
                    .as_str()
                    .or(doc["target_language"].as_str())
                    .unwrap_or("zh")
                    .into(),
                group: String::new(),
                enabled: row["enabled"] != false,
                case_sensitive: row["case_sensitive"] == true,
                whole_word: row["whole_word"] != false,
            });
        }
    } else {
        let mut rows = delimited(text, if ext == "csv" { ',' } else { '\t' })?;
        if rows
            .first()
            .is_some_and(|r| r.first().is_some_and(|s| s == "source" || s == "原文"))
        {
            rows.remove(0);
        }
        if rows.len() > 10000 {
            return Err("术语库最多保存 10000 条术语".into());
        }
        for row in rows {
            if row.len() < 2 {
                return Err("术语文件每行至少需要原文和译文两列".into());
            }
            entries.push(Term {
                id: String::new(),
                source: row[0].clone(),
                target: row[1].clone(),
                source_language: row
                    .get(2)
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or("en".into()),
                target_language: row
                    .get(3)
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or("zh".into()),
                group: String::new(),
                case_sensitive: row.get(5).is_some_and(|s| s == "true"),
                whole_word: row.get(6).is_none_or(|s| s != "false"),
                enabled: row.get(7).is_none_or(|s| s != "false"),
            });
        }
    }
    name = clean(&name, 80)?;
    if [
        "*",
        "__none__",
        "__default__",
        "通用词库",
        "全部词库",
        "不使用词库",
    ]
    .contains(&name.as_str())
    {
        return Err("词库名称不能为空或使用保留名称".into());
    }
    let mut unique = BTreeMap::new();
    for mut t in entries {
        check_languages(&t.source_language, &t.target_language)?;
        t.source = clean(&t.source, 160)?;
        t.target = clean(&t.target, 160)?;
        t.group = name.clone();
        unique.insert(key(&t), t);
    }
    Ok((name, unique.into_values().collect()))
}
fn replace(
    store: &mut Store,
    file: &str,
    stamp: &str,
    name: String,
    terms: Vec<Term>,
) -> Result<(), String> {
    if store
        .folder_sources
        .iter()
        .any(|(other, receipt)| other != file && receipt.group == name)
    {
        return Err("词库文件名称重复，请修改文件名或 name".into());
    }
    let mut candidate = store.clone();
    let old = candidate
        .folder_sources
        .get(file)
        .cloned()
        .unwrap_or_default();
    detach(&mut candidate, &old);
    let mut existing: HashSet<_> = candidate.terms.iter().map(key).collect();
    let mut fresh = vec![];
    for term in terms {
        if existing.insert(key(&term)) {
            fresh.push(term);
        }
    }
    if candidate.terms.len() + fresh.len() > 10000 {
        return Err("术语库最多保存 10000 条术语".into());
    }
    let created = old.created_group || !candidate.groups.contains(&name);
    let mut owned = BTreeMap::new();
    if !candidate.groups.contains(&name) {
        candidate.groups.push(name.clone());
    }
    for mut term in fresh {
        term.id = crate::id();
        owned.insert(term.id.clone(), signature(&term));
        candidate.terms.push(term);
    }
    candidate.folder_sources.insert(
        file.into(),
        Source {
            stamp: stamp.into(),
            group: name,
            owned,
            created_group: created,
            error: String::new(),
        },
    );
    *store = candidate;
    Ok(())
}
fn scan(store: &mut Store, dir: &Path) -> Result<bool, String> {
    let mut changed = false;
    let mut paths = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| {
            e.path()
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| ["json", "csv", "tsv"].contains(&x.to_ascii_lowercase().as_str()))
        })
        .collect::<Vec<_>>();
    paths.sort_by_key(|e| e.file_name());
    let present: HashSet<String> = paths
        .iter()
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .collect();
    let removed = store
        .folder_sources
        .keys()
        .filter(|k| !present.contains(*k))
        .cloned()
        .collect::<Vec<_>>();
    for file in removed {
        if let Some(old) = store.folder_sources.remove(&file) {
            detach(store, &old);
            changed = true;
        }
    }
    for entry in paths.into_iter() {
        let Some(file) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let metadata = entry.metadata().map_err(|e| e.to_string())?;
        let stamp = format!(
            "{}:{}",
            metadata.len(),
            metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        if store
            .folder_sources
            .get(&file)
            .is_some_and(|r| r.stamp == stamp && r.error.is_empty())
        {
            continue;
        }
        let loaded = (|| {
            if metadata.len() > 20_000_000 {
                return Err("词库文件不能超过 20 MB".into());
            }
            let bytes =
                fs::read_to_string(entry.path()).map_err(|_| "请使用 UTF-8 编码的词库文件")?;
            let (name, terms) = parse(&entry.path(), &bytes)?;
            replace(store, &file, &stamp, name, terms)
        })();
        if let Err(error) = loaded {
            let receipt = store.folder_sources.entry(file).or_default();
            receipt.stamp = stamp;
            receipt.error = error;
        }
        changed = true;
    }
    if !store.active_group.is_empty()
        && !store.groups.contains(&store.active_group)
        && !["*", "__none__"].contains(&store.active_group.as_str())
    {
        store.active_group.clear();
    }
    Ok(changed)
}
pub fn sync() -> Result<(), String> {
    let _guard = WRITE.lock().map_err(|_| "词库状态锁定")?;
    let saved = read()?;
    let dir = directory_for(&saved)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut stamps = BTreeMap::new();
    for entry in fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        if !entry
            .path()
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| ["json", "csv", "tsv"].contains(&s.to_ascii_lowercase().as_str()))
        {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if let Ok(m) = entry.metadata() {
            stamps.insert(
                name,
                format!(
                    "{}:{}",
                    m.len(),
                    m.modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_nanos())
                        .unwrap_or(0)
                ),
            );
        }
    }
    if stamps.len() == saved.folder_sources.len()
        && stamps
            .iter()
            .all(|(k, v)| saved.folder_sources.get(k).is_some_and(|s| s.stamp == *v))
    {
        return Ok(());
    }
    let mut store = (*saved).clone();
    if scan(&mut store, &dir)? {
        persist(store)?;
    }
    Ok(())
}
fn initialize_folder(store: &mut Store, dir: &Path) -> Result<bool, String> {
    if store.folder_initialized {
        return Ok(false);
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut banks: BTreeMap<String, Vec<Term>> = BTreeMap::new();
    for t in &store.terms {
        if !t.group.is_empty() {
            banks.entry(t.group.clone()).or_default().push(t.clone());
        }
    }
    let local_ids: HashSet<String> = store.terms.iter().map(|t| t.id.clone()).collect();
    for (name, terms) in banks {
        if store
            .folder_sources
            .values()
            .any(|source| source.group == name)
        {
            continue;
        }
        if [
            "*",
            "__none__",
            "__default__",
            "通用词库",
            "全部词库",
            "不使用词库",
        ]
        .contains(&name.as_str())
        {
            continue;
        }
        let safe = name
            .chars()
            .map(|c| {
                if c.is_control() || "/\\:*?\"<>|".contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .collect::<String>();
        let safe = safe.trim_end_matches([' ', '.']);
        let suffix = format!("{:x}", Sha256::digest(name.as_bytes()));
        let device = [
            "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6",
            "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7",
            "LPT8", "LPT9",
        ]
        .contains(&safe.to_ascii_uppercase().as_str());
        let filename = if safe == name && !safe.is_empty() && !device {
            format!("{safe}.json")
        } else {
            format!("library-{safe}-{}.json", &suffix[..8])
        };
        let file = dir.join(filename);
        if !file.exists() {
            crate::config::atomic(&file, &json!({"name":name,"terms":&terms}))?;
            // Exported local banks become normal folder-managed files.
            // Later UI edits change the signature and remain protected.
            if terms.iter().all(|t| local_ids.contains(&t.id)) {
                let metadata = fs::metadata(&file).map_err(|e| e.to_string())?;
                let stamp = format!(
                    "{}:{}",
                    metadata.len(),
                    metadata
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_nanos())
                        .unwrap_or(0)
                );
                store.folder_sources.insert(
                    file.file_name().unwrap().to_string_lossy().into_owned(),
                    Source {
                        stamp,
                        group: name,
                        owned: terms.iter().map(|t| (t.id.clone(), signature(t))).collect(),
                        created_group: true,
                        error: String::new(),
                    },
                );
            }
        }
    }
    store.folder_initialized = true;
    Ok(true)
}
pub fn initialize() -> Result<(), String> {
    sync()?;
    {
        let _guard = WRITE.lock().map_err(|_| "词库状态锁定")?;
        let mut store = (*read()?).clone();
        let dir = directory_for(&store)?;
        if initialize_folder(&mut store, &dir)? {
            persist(store)?;
        }
    }
    sync()
}
pub fn open() -> Result<Value, String> {
    let path = directory()?;
    fs::create_dir_all(&path).map_err(|e| format!("无法访问词库文件夹：{e}"))?;
    let path = display_path(&fs::canonicalize(path).map_err(|e| e.to_string())?);
    crate::system::open_external(&path).map_err(|e| format!("无法打开词库文件夹：{e}"))?;
    Ok(json!({"path":path}))
}
static WATCHING: AtomicBool = AtomicBool::new(false);
pub fn watch() {
    if WATCHING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(2));
        let _ = sync();
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_use_creates_an_empty_folder_and_preserves_existing_terms() {
        let root = std::env::temp_dir().join(format!(
            "paperbridge-termbase-init-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        let empty = root.join("empty");
        let mut fresh = Store::default();
        assert!(initialize_folder(&mut fresh, &empty).unwrap());
        assert!(fresh.terms.is_empty());
        assert!(fresh.groups.is_empty());
        assert!(fresh.installed_libraries.is_empty());
        assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
        assert!(!initialize_folder(&mut fresh, &empty).unwrap());

        let existing = root.join("existing");
        let mut legacy = Store::default();
        legacy.terms = parse(Path::new("Personal.csv"), "source,target,source_language,target_language\nfission,用户译法,en,zh").unwrap().1;
        assert!(initialize_folder(&mut legacy, &existing).unwrap());
        let saved = existing.join("Personal.json");
        assert!(fs::read_to_string(&saved).unwrap().contains("用户译法"));
        assert_eq!(legacy.terms[0].target, "用户译法");
        assert_eq!(fs::read_dir(&existing).unwrap().count(), 1);
        assert!(!initialize_folder(&mut legacy, &existing).unwrap());
    }
    #[test]
    fn folder_updates_are_atomic_and_manual_edits_survive_removal() {
        let mut s = Store::default();
        let (name, terms) = parse(
            Path::new("物理.csv"),
            "source,target,source_language,target_language\nfission,裂变,en,zh\nneutron,中子,en,zh",
        )
        .unwrap();
        replace(&mut s, "物理.csv", "1", name, terms).unwrap();
        assert_eq!(s.terms.len(), 2);
        s.terms[0].target = "用户译法".into();
        let old = s.folder_sources.remove("物理.csv").unwrap();
        detach(&mut s, &old);
        assert_eq!(s.terms.len(), 1);
        assert_eq!(s.terms[0].target, "用户译法");
    }
    #[test]
    fn folder_json_pairs_validate_names_and_languages() {
        let (name, terms) = parse(
            Path::new("医学.json"),
            r#"{"name":"医学","terms":[["heart","心脏"]]}"#,
        )
        .unwrap();
        assert_eq!(name, "医学");
        assert_eq!(terms[0].source_language, "en");
        assert!(parse(Path::new("__none__.json"), r#"[["a","b"]]"#).is_err());
        assert!(parse(Path::new("a.json"),r#"{"terms":[{"source":"a","target":"b","source_language":"en","target_language":"en"}]}"#).is_err());
    }
}
