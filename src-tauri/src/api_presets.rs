use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Mutex;
use tauri::Emitter;
static CHANGE: Mutex<()> = Mutex::new(());
pub fn label(id: &str) -> &str {
    match id {
        "openai" => "OpenAI",
        "openai-compatible" => "自定义 API",
        "gemini" => "Gemini",
        "anthropic" => "Claude",
        "deepl" => "DeepL API",
        "libretranslate" => "LibreTranslate",
        "lingva" => "Lingva",
        _ => id,
    }
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}
pub fn engine_id(id: &str) -> String {
    format!("preset:{id}")
}
pub fn find<'a>(engine: &str, c: &'a Value) -> Option<&'a Value> {
    let id = engine.strip_prefix("preset:")?;
    c["api_presets"].as_array()?.iter().find(|p| p["id"] == id)
}
pub fn exists(engine: &str, c: &Value) -> bool {
    crate::providers::ENGINES.contains(&engine) || find(engine, c).is_some()
}
pub fn supports_ocr(provider: &str) -> bool {
    ["openai", "openai-compatible", "gemini", "anthropic"].contains(&provider)
}
pub fn preset_supports_ocr(preset: &Value) -> bool {
    supports_ocr(preset["provider"].as_str().unwrap_or(""))
        && (preset["profile"]["vision"] == true || preset["profile"]["direct"] == true)
}
pub fn ocr_exists(engine: &str, c: &Value) -> bool {
    matches!(
        engine,
        "RapidOCR"
            | "PaddleOCR-VL-1.8"
            | "EasyOCR"
            | "Tesseract"
            | "OpenAI API"
            | "Custom API"
            | "Gemini API"
            | "Claude API"
    ) || (engine == "Windows" && cfg!(windows))
        || find(engine, c).is_some_and(preset_supports_ocr)
}
pub fn normalize_ocr_engine(c: &mut Value) -> bool {
    if c["ocr_engine"]
        .as_str()
        .is_some_and(|engine| engine.starts_with("preset:") && !ocr_exists(engine, c))
    {
        c["ocr_engine"] = json!("RapidOCR");
        return true;
    }
    false
}
pub fn clean(p: &Value) -> Result<Value, String> {
    let id = p["id"].as_str().ok_or("预设标识无效")?;
    if !valid_id(id) {
        return Err("预设标识无效".into());
    }
    let name = p["name"].as_str().unwrap_or("").trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err("请填写 1–60 字的预设名称".into());
    }
    let provider = p["provider"].as_str().ok_or("请选择服务类型")?;
    let profile = crate::providers::clean_profile(provider, &p["profile"])?;
    Ok(
        json!({"id":id,"name":name,"provider":provider,"profile":profile,"legacy_credentials":p["legacy_credentials"].as_bool().unwrap_or(false),"key_disabled":p["key_disabled"].as_bool().unwrap_or(false)}),
    )
}
pub fn clean_list(value: &Value) -> Result<Value, String> {
    let list = value.as_array().ok_or("API 预设格式无效")?;
    if list.len() > 200 {
        return Err("最多保存 200 个预设".into());
    }
    let mut ids = std::collections::HashSet::new();
    let mut names = std::collections::HashSet::new();
    let mut out = Vec::new();
    for p in list {
        let p = clean(p)?;
        if !ids.insert(p["id"].as_str().unwrap().to_owned())
            || !names.insert(p["name"].as_str().unwrap().to_lowercase())
        {
            return Err("预设名称或标识重复".into());
        }
        out.push(p)
    }
    Ok(json!(out))
}
pub fn migrate(c: &mut Value) -> bool {
    if c["api_presets"].is_array() {
        return false;
    }
    let mut list = Vec::new();
    for provider in [
        "openai",
        "openai-compatible",
        "gemini",
        "anthropic",
        "deepl",
        "libretranslate",
        "lingva",
    ] {
        let old_ocr = match provider {
            "openai" => "OpenAI API",
            "openai-compatible" => "Custom API",
            "gemini" => "Gemini API",
            "anthropic" => "Claude API",
            _ => "",
        };
        let selected =
            c["translator_engine"] == provider && !matches!(provider, "lingva" | "libretranslate");
        let ocr = !old_ocr.is_empty() && c["ocr_engine"] == old_ocr;
        if !c["api_providers"][provider].is_object() && !selected && !ocr {
            continue;
        }
        let Ok(profile) = crate::providers::clean_profile(provider, &c["api_providers"][provider])
        else {
            continue;
        };
        let id = format!("legacy-{provider}");
        list.push(json!({"id":id,"name":label(provider),"provider":provider,"profile":profile,"legacy_credentials":true,"key_disabled":false}));
        if selected {
            c["translator_engine"] = json!(engine_id(&id));
        }
        if ocr {
            c["ocr_engine"] = json!(engine_id(&id));
        }
    }
    c["api_presets"] = json!(list);
    true
}
fn account(p: &Value) -> String {
    format!(
        "{}:{}:{:x}",
        p["id"].as_str().unwrap_or(""),
        p["provider"].as_str().unwrap_or(""),
        Sha256::digest(p["profile"]["url"].as_str().unwrap_or("").as_bytes())
    )
}
fn target(p: &Value) -> String {
    format!("PaperBridge.Preset/{}", account(p))
}
pub fn secret(p: &Value) -> String {
    if p["key_disabled"] == true {
        return String::new();
    }
    if let Some((_, value)) = crate::system::credential_read(&target(p)) {
        return value;
    }
    if p["legacy_credentials"] == true {
        return crate::providers::key(
            p["provider"].as_str().unwrap_or(""),
            p["profile"]["url"].as_str().unwrap_or(""),
        );
    }
    String::new()
}
fn write_secret(p: &Value, key: &str) -> Result<(), String> {
    crate::system::credential_write(&target(p), &account(p), key)
}
pub fn public_list(c: &Value) -> Value {
    json!(c["api_presets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let mut p = p.clone();
            p["has_key"] = json!(!secret(&p).is_empty());
            p
        })
        .collect::<Vec<_>>())
}
pub fn resolve(engine: &str, c: &Value) -> Result<(String, Value, String), String> {
    if engine.starts_with("preset:") {
        let p = find(engine, c).ok_or("API 预设不存在，请重新选择")?;
        let provider = p["provider"].as_str().ok_or("预设服务无效")?;
        return Ok((
            provider.into(),
            crate::providers::clean_profile(provider, &p["profile"])?,
            secret(p),
        ));
    }
    let profile = crate::providers::clean_profile(engine, &c["api_providers"][engine])?;
    let key = crate::providers::key(engine, profile["url"].as_str().unwrap_or(""));
    Ok((engine.into(), profile, key))
}
pub fn profile(engine: &str, c: &Value) -> Value {
    find(engine, c)
        .map(|p| p["profile"].clone())
        .unwrap_or_else(|| c["api_providers"][engine].clone())
}
fn notify(selected: Option<&str>) -> Result<Value, String> {
    let c = crate::config::read()?;
    let value = json!({"presets":public_list(&c),"selected":selected});
    if let Some(app) = crate::system::APP.get() {
        let _ = app.emit("api-presets-changed", &value);
    }
    Ok(value)
}
#[tauri::command]
pub async fn save_api_preset(
    mut preset: Value,
    key: String,
    select: bool,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = CHANGE.lock().map_err(|_| "预设正在修改")?;
        let c = crate::config::read()?;
        if preset["id"].as_str().unwrap_or("").is_empty() {
            preset["id"] = json!(format!("api-{}", crate::id()));
        }
        let engine = engine_id(preset["id"].as_str().unwrap());
        let old = find(&engine, &c);
        preset["legacy_credentials"] = json!(
            key.is_empty()
                && old.is_some_and(|p| p["legacy_credentials"] == true
                    && p["provider"] == preset["provider"]
                    && p["profile"]["url"] == preset["profile"]["url"])
        );
        preset["key_disabled"] =
            json!(key.is_empty() && old.is_some_and(|p| p["key_disabled"] == true));
        let preset = clean(&preset)?;
        let mut list = c["api_presets"].as_array().cloned().unwrap_or_default();
        if let Some(index) = list.iter().position(|p| p["id"] == preset["id"]) {
            list[index] = preset.clone();
        } else {
            list.push(preset.clone());
        }
        let list = clean_list(&json!(list))?;
        if !key.is_empty() {
            write_secret(&preset, &key)?;
        }
        let mut values = json!({"api_presets":list});
        if select {
            values["translator_engine"] = json!(engine);
        }
        crate::config::save(values)?;
        let mut out = notify(if select { Some(&engine) } else { None })?;
        out["id"] = preset["id"].clone();
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn copy_api_preset(id: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = CHANGE.lock().map_err(|_| "预设正在修改")?;
        let c = crate::config::read()?;
        let mut p = find(&engine_id(&id), &c).cloned().ok_or("预设不存在")?;
        let key = secret(&p);
        let original = p["name"].as_str().unwrap_or("API").to_owned();
        p["id"] = json!(format!("api-{}", crate::id()));
        p["legacy_credentials"] = json!(false);
        let mut suffix = 1;
        loop {
            let count = if suffix == 1 {
                String::new()
            } else {
                format!(" {suffix}")
            };
            let name = crate::localization::text("{0} 副本{1}")
                .replace("{1}", &count)
                .replace("{0}", &original.chars().take(48).collect::<String>());
            if !c["api_presets"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x["name"] == name)
            {
                p["name"] = json!(name);
                break;
            }
            suffix += 1;
        }
        if !key.is_empty() {
            write_secret(&p, &key)?;
        }
        let mut list = c["api_presets"].as_array().cloned().unwrap_or_default();
        list.push(p.clone());
        crate::config::save(json!({"api_presets":list}))?;
        let mut out = notify(None)?;
        out["id"] = p["id"].clone();
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn reorder_api_presets(ids: Vec<String>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = CHANGE.lock().map_err(|_| "预设正在修改")?;
        let c = crate::config::read()?;
        let list = reordered(
            c["api_presets"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[]),
            &ids,
        )?;
        crate::config::save(json!({"api_presets":list}))?;
        notify(None)
    })
    .await
    .map_err(|e| e.to_string())?
}
fn reordered(list: &[Value], ids: &[String]) -> Result<Vec<Value>, String> {
    if ids.len() != list.len() {
        return Err("预设列表已更新，请刷新后重试".into());
    }
    let mut seen = std::collections::HashSet::new();
    ids.iter()
        .map(|id| {
            if !seen.insert(id) {
                return Err("预设顺序无效".into());
            }
            list.iter()
                .find(|p| p["id"] == id.as_str())
                .cloned()
                .ok_or_else(|| "预设列表已更新，请刷新后重试".into())
        })
        .collect()
}
#[tauri::command]
pub async fn remove_api_preset(id: String, key_only: bool) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = CHANGE.lock().map_err(|_| "预设正在修改")?;
        let c = crate::config::read()?;
        let engine = engine_id(&id);
        let p = find(&engine, &c).cloned().ok_or("预设不存在")?;
        let mut list = c["api_presets"].as_array().cloned().unwrap_or_default();
        let mut values = json!({});
        if key_only {
            for item in &mut list {
                if item["id"] == id {
                    item["legacy_credentials"] = json!(false);
                    item["key_disabled"] = json!(true);
                }
            }
        } else {
            list.retain(|item| item["id"] != id);
            if c["translator_engine"] == engine {
                values["translator_engine"] = json!("hymt");
            }
            if c["ocr_engine"] == engine {
                values["ocr_engine"] = json!("RapidOCR");
            }
        }
        values["api_presets"] = json!(list);
        crate::config::save(values)?;
        let _ = keyring::Entry::new("PaperBridge", &target(&p)).and_then(|e| e.delete_credential());
        notify(None)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reorder_keeps_complete_profiles_and_rejects_stale_or_duplicate_ids() {
        let list = vec![
            json!({"id":"a","name":"A","legacy_credentials":true,"profile":{"model":"test"}}),
            json!({"id":"b","key_disabled":true}),
        ];
        let out = reordered(&list, &["b".into(), "a".into()]).unwrap();
        assert_eq!(out, vec![list[1].clone(), list[0].clone()]);
        assert!(reordered(&list, &["a".into(), "a".into()]).is_err());
        assert!(reordered(&list, &["a".into()]).is_err());
        assert!(reordered(&list, &["a".into(), "missing".into()]).is_err());
    }
    #[test]
    fn ocr_choices_require_an_image_mode() {
        let c = json!({"api_presets":[{"id":"reader","provider":"openai-compatible","profile":{"vision":true}}, {"id":"direct","provider":"gemini","profile":{"vision":true,"direct":true}}, {"id":"text","provider":"openai","profile":{"vision":false}}, {"id":"deepl","provider":"deepl","profile":{"vision":true}}]});
        for engine in [
            "RapidOCR",
            "EasyOCR",
            "Tesseract",
            "preset:reader",
            "preset:direct",
        ] {
            assert!(ocr_exists(engine, &c));
        }
        for engine in [
            "hymt",
            "hymt3",
            "google",
            "preset:text",
            "preset:deepl",
            "preset:missing",
        ] {
            assert!(!ocr_exists(engine, &c));
        }
    }
    #[test]
    fn switching_a_selected_ocr_preset_to_text_keeps_the_preset_and_resets_ocr() {
        let mut c = json!({"ocr_engine":"preset:reader","api_presets":[{"id":"reader","provider":"openai","profile":{"vision":true,"model":"fixture"}}]});
        assert!(!normalize_ocr_engine(&mut c));
        c["api_presets"][0]["profile"]["vision"] = json!(false);
        assert!(normalize_ocr_engine(&mut c));
        assert_eq!(c["ocr_engine"], "RapidOCR");
        assert_eq!(c["api_presets"][0]["profile"]["model"], "fixture");
    }
    #[test]
    fn migration_keeps_profile_and_active_selection() {
        let mut c = json!({"translator_engine":"gemini","ocr_engine":"Gemini API","api_providers":{"gemini":{"url":"https://generativelanguage.googleapis.com/v1beta","model":"test","vision":true}}});
        assert!(migrate(&mut c));
        assert_eq!(c["translator_engine"], "preset:legacy-gemini");
        assert_eq!(c["ocr_engine"], "preset:legacy-gemini");
        assert_eq!(c["api_presets"][0]["profile"]["model"], "test");
        assert!(!migrate(&mut c));
    }
    #[test]
    fn preset_credentials_are_isolated() {
        let a =
            json!({"id":"one","provider":"openai","profile":{"url":"https://api.openai.com/v1"}});
        let mut b = a.clone();
        b["id"] = json!("two");
        assert_ne!(target(&a), target(&b));
        b = a.clone();
        b["profile"]["url"] = json!("https://other.example/v1");
        assert_ne!(target(&a), target(&b));
    }
}
