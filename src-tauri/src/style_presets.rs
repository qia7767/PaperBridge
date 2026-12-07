//! Named popup color/font presets. This store is separate from live settings drafts.
use serde_json::{json, Value};
use std::{fs, sync::Mutex};
use tauri::Emitter;

static WRITE: Mutex<()> = Mutex::new(());
const KINDS: [&str; 3] = ["translation", "ocr_only", "dynamic"];

fn empty() -> Value {
    json!({"version":1,"revision":0,"presets":{"translation":[],"ocr_only":[],"dynamic":[]}})
}
fn name(value: &Value) -> Result<String, String> {
    let raw = value.as_str().unwrap_or("");
    if raw.chars().any(char::is_control) || raw.chars().count() > 60 || raw.trim().is_empty() {
        return Err("预设名称应为单行且为 1–60 个字符".into());
    }
    Ok(raw.trim().to_owned())
}
fn payload(value: &Value, kind: &str) -> Result<Value, String> {
    let clean = super::validate_preset(
        &json!({"format":"paperbridge-popup-style","version":1,
        "kind":kind,"style":value["style"],"controls":value["controls"]}),
        kind,
    )?;
    let colors: Vec<Value> = clean["controls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| json!({"id":row["id"],"background":row["background"],"opacity":row["opacity"],"border":row["border"],"border_opacity":row["border_opacity"]}))
        .collect();
    Ok(json!({"style":clean["style"],"controls":colors}))
}
fn read(path: &std::path::Path, settings: &Value) -> Result<(Value, bool), String> {
    if !path.exists() {
        return Ok((empty(), false));
    }
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 2 * 1024 * 1024 {
        return Err("样式预设库过大，请检查预设文件".into());
    }
    let source: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|_| "样式预设库格式无效，原文件已保留")?;
    if source["version"] != 1 {
        return Err("样式预设库版本不受支持".into());
    }
    let mut out = empty();
    let mut upgraded_highlight = false;
    out["revision"] = json!(source["revision"].as_u64().unwrap_or(0));
    for kind in KINDS {
        let rows = source["presets"][kind]
            .as_array()
            .ok_or("样式预设库格式无效，原文件已保留")?;
        if rows.len() > 100 {
            return Err("此类小窗最多保存 100 个样式预设".into());
        }
        let mut seen = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for row in rows {
            upgraded_highlight |= row["style"]["sentence_highlight_enabled"].is_null()
                || row["style"]["sentence_highlight_color"].is_null();
            let id = row["id"]
                .as_str()
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 64
                        && s.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
                })
                .ok_or("样式预设库格式无效，原文件已保留")?;
            let label = name(&row["name"])?;
            if !seen.insert(id) || !names.insert(label.to_lowercase()) {
                return Err("样式预设库包含重复项目".into());
            }
            let mut upgraded = row.clone();
            let mut legacy = settings.clone();
            legacy["result_styles"] = json!({kind:row["style"]});
            upgraded["style"] = super::from_settings(&legacy)[kind].clone();
            let data = payload(&upgraded, kind)?;
            out["presets"][kind].as_array_mut().unwrap().push(
                json!({"id":id,"name":label,"style":data["style"],"controls":data["controls"]}),
            );
        }
    }
    Ok((out, upgraded_highlight))
}
fn edit(store: &mut Value, action: &str, kind: &str, value: &Value) -> Result<String, String> {
    let rows = store["presets"][kind]
        .as_array_mut()
        .ok_or("小窗类型无效")?;
    let id = value["id"].as_str().unwrap_or("");
    if id == "paperbridge-default" {
        return Err("默认样式不可修改".into());
    }
    let index = rows.iter().position(|row| row["id"] == id);
    if action != "create" && index.is_none() {
        return Err("样式预设不存在，请刷新后重试".into());
    }
    let label = if ["create", "rename"].contains(&action) {
        let label = name(&value["name"])?;
        if rows.iter().any(|row| {
            (action == "create" || row["id"] != id)
                && row["name"].as_str().unwrap_or("").to_lowercase() == label.to_lowercase()
        }) {
            return Err("预设名称已存在".into());
        }
        Some(label)
    } else {
        None
    };
    let selected = match action {
        "create" => {
            if rows.len() >= 100 {
                return Err("此类小窗最多保存 100 个样式预设".into());
            }
            let data = payload(value, kind)?;
            let id = crate::id();
            rows.push(json!({"id":id,"name":label.unwrap(),"style":data["style"],"controls":data["controls"]}));
            id
        }
        "update" => {
            let data = payload(value, kind)?;
            let row = &mut rows[index.unwrap()];
            row["style"] = data["style"].clone();
            row["controls"] = data["controls"].clone();
            id.to_owned()
        }
        "rename" => {
            rows[index.unwrap()]["name"] = json!(label.unwrap());
            id.to_owned()
        }
        "delete" => {
            rows.remove(index.unwrap());
            String::new()
        }
        _ => return Err("样式预设操作无效".into()),
    };
    store["revision"] = json!(store["revision"].as_u64().unwrap_or(0).saturating_add(1));
    Ok(selected)
}
pub fn manage(
    app: &tauri::AppHandle,
    action: &str,
    kind: &str,
    value: &Value,
) -> Result<Value, String> {
    let _guard = WRITE.lock().map_err(|_| "样式预设库正在使用中")?;
    let path = crate::root()?.join("data/popup-style-presets.json");
    let (mut store, upgraded) = read(&path, &crate::config::read()?)?;
    if upgraded {
        crate::config::atomic(&path, &store)?;
    }
    if action == "list" {
        return Ok(store);
    }
    let selected = edit(&mut store, action, kind, value)?;
    crate::config::atomic(&path, &store)?;
    let _ = app.emit(
        "popup-style-presets-changed",
        json!({"revision":store["revision"],"kind":kind}),
    );
    store["selected_id"] = json!(selected);
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_preset_cannot_be_overwritten_renamed_or_deleted() {
        let mut store = empty();
        let original = store.clone();
        for action in ["update", "rename", "delete"] {
            assert_eq!(
                edit(
                    &mut store,
                    action,
                    "translation",
                    &json!({"id":"paperbridge-default","name":"Other"})
                )
                .unwrap_err(),
                "默认样式不可修改"
            );
            assert_eq!(store, original);
        }
    }
    fn sample(label: &str) -> Value {
        json!({"name":label,"style":super::super::defaults()["translation"],"controls":crate::toolbar::defaults()["translation"]})
    }
    #[test]
    fn named_presets_are_independent_and_keep_only_style_fields() {
        let mut store = empty();
        let first = edit(&mut store, "create", "translation", &sample("Reading")).unwrap();
        let second = edit(&mut store, "create", "translation", &sample("Night")).unwrap();
        assert_ne!(first, second);
        assert_eq!(store["presets"]["translation"].as_array().unwrap().len(), 2);
        assert!(edit(&mut store, "create", "translation", &sample(" reading ")).is_err());
        assert!(edit(&mut store, "create", "translation", &sample("bad\nname")).is_err());
        edit(&mut store, "create", "dynamic", &sample("Reading")).unwrap();
        let mut update = sample("ignored");
        update["id"] = json!(first);
        update["style"]["source"]["color"] = json!("#123456");
        update["style"]["private"] = json!("discard");
        edit(&mut store, "update", "translation", &update).unwrap();
        assert_eq!(
            store["presets"]["translation"][0]["style"]["source"]["color"],
            "#123456"
        );
        assert!(store["presets"]["translation"][0]["style"]["private"].is_null());
        assert!(store["presets"]["translation"][0]["controls"][0]["width"].is_null());
        edit(
            &mut store,
            "rename",
            "translation",
            &json!({"id":first,"name":"Paper"}),
        )
        .unwrap();
        assert!(edit(
            &mut store,
            "rename",
            "translation",
            &json!({"id":first,"name":"Night"})
        )
        .is_err());
        edit(&mut store, "delete", "translation", &json!({"id":first})).unwrap();
        assert_eq!(store["presets"]["translation"][0]["id"], second);
        assert_eq!(store["presets"]["dynamic"].as_array().unwrap().len(), 1);
    }
    #[test]
    fn stored_library_roundtrips_without_changing_active_window_settings() {
        let path = std::env::temp_dir().join(format!("paperbridge-styles-{}.json", crate::id()));
        let mut store = empty();
        let id = edit(&mut store, "create", "ocr_only", &sample("OCR")).unwrap();
        crate::config::atomic(&path, &store).unwrap();
        let (loaded, upgraded) = read(&path, &json!({})).unwrap();
        assert!(!upgraded);
        assert_eq!(loaded, store);
        assert_eq!(loaded["presets"]["ocr_only"][0]["id"], id);
        let mut legacy = store.clone();
        let style = legacy["presets"]["ocr_only"][0]["style"]
            .as_object_mut()
            .unwrap();
        style.remove("sentence_highlight_enabled");
        style.remove("sentence_highlight_color");
        crate::config::atomic(&path, &legacy).unwrap();
        let (upgraded, changed) = read(
            &path,
            &json!({"sentence_highlight_enabled":false,"sentence_highlight_color":"#ee55aa"}),
        )
        .unwrap();
        assert!(changed);
        assert_eq!(
            upgraded["presets"]["ocr_only"][0]["style"]["sentence_highlight_color"],
            "#ee55aa"
        );
        crate::config::atomic(&path, &upgraded).unwrap();
        let (again, changed) = read(
            &path,
            &json!({"sentence_highlight_enabled":true,"sentence_highlight_color":"#ffffff"}),
        )
        .unwrap();
        assert!(!changed);
        assert_eq!(again, upgraded);
        fs::write(&path, b"invalid").unwrap();
        assert!(read(&path, &json!({})).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"invalid");
        fs::remove_file(path).unwrap();
    }
}
