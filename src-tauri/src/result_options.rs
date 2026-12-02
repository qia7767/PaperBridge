//! Keep window controls separate from translated text, model choices and geometry.
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};
use tauri::WebviewWindow;

static OPEN: LazyLock<Mutex<HashMap<String, (String, Value)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static SAVE: Mutex<()> = Mutex::new(());
fn category(mode: &str) -> &str {
    match mode {
        "ocr_only" => "ocr_only",
        "dynamic" => "dynamic",
        _ => "translation",
    }
}
fn defaults() -> Value {
    json!({"collapsed":false,"immersive":false,"pinned":true,"scale":1.0,"clipboard":false,"dynamic_auto":false,"region_visible":false,"direction_locked":false,"library":"__default__"})
}
pub fn locked_direction(value: &Value) -> Option<(&str, &str)> {
    if value["direction_locked"] != true {
        return None;
    }
    let source = value["direction_source"].as_str()?;
    let target = value["direction_target"].as_str()?;
    (source != target
        && crate::providers::language_exists(source)
        && crate::providers::language_exists(target))
    .then_some((source, target))
}
pub fn apply_direction(payload: &mut Value, options: &Value) {
    if payload["mode"] == "ocr_only" {
        return;
    }
    let Some((source, target)) = locked_direction(options) else {
        return;
    };
    let changed = payload["source_code"] != source || payload["target_code"] != target;
    payload["source_code"] = json!(source);
    payload["target_code"] = json!(target);
    // A translation supplied for another direction must never be relabelled.
    if changed
        && payload["translated"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    {
        payload["translated"] = json!("");
        payload["pending"] = json!(
            payload["ocr_pending"] != true
                && payload["source"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty())
                && payload["mode"] != "dynamic"
        );
    }
}
fn clean(value: &Value) -> Value {
    let mut out = defaults();
    if let Some(library) = value["library"]
        .as_str()
        .filter(|s| s.chars().count() <= 60 && !s.contains(['\n', '\r', '\0']))
    {
        out["library"] = json!(library);
    }
    for key in [
        "collapsed",
        "pinned",
        "clipboard",
        "dynamic_auto",
        "region_visible",
        "immersive",
    ] {
        if let Some(value) = value[key].as_bool() {
            out[key] = json!(value);
        }
    }
    if let Some(scale) = value["scale"].as_f64().filter(|value| value.is_finite()) {
        out["scale"] = json!((scale.clamp(0.1, 2.0) * 10.0).round() / 10.0);
    }
    if let Some((source, target)) = locked_direction(value) {
        out["direction_locked"] = json!(true);
        out["direction_source"] = json!(source);
        out["direction_target"] = json!(target);
    }
    out
}
fn saved() -> Value {
    let Some(path) = crate::root()
        .ok()
        .map(|p| p.join("data/result-options.json"))
    else {
        return json!({});
    };
    if std::fs::metadata(&path).is_ok_and(|m| m.len() <= 32768) {
        if let Some(value) = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .filter(Value::is_object)
        {
            return value;
        }
    }
    json!({})
}
pub fn opening(config: &Value, mode: &str) -> Value {
    let previous = if config["result_open_behavior"] == "previous" {
        saved()
    } else {
        Value::Null
    };
    opening_from(config, mode, &previous)
}
fn opening_from(config: &Value, mode: &str, previous: &Value) -> Value {
    if config["result_open_behavior"] == "previous" {
        clean(&previous[category(mode)])
    } else {
        let mut v = defaults();
        v["immersive"] = config["result_styles"][category(mode)]["immersive_default"].clone();
        if !v["immersive"].is_boolean() {
            v["immersive"] = json!(false);
        }
        v
    }
}
pub fn register(label: &str, mode: &str, options: &Value) {
    if let Ok(mut open) = OPEN.lock() {
        open.insert(label.into(), (category(mode).into(), clean(options)));
    }
}
pub fn current(label: &str) -> Value {
    OPEN.lock()
        .ok()
        .and_then(|open| open.get(label).map(|(_, value)| value.clone()))
        .unwrap_or_else(defaults)
}
pub fn patch(label: &str, options: &Value) {
    if let Ok(mut open) = OPEN.lock() {
        if let Some((_, value)) = open.get_mut(label) {
            if let Some(options) = options.as_object() {
                for (key, next) in options {
                    value[key] = next.clone();
                }
            }
            *value = clean(value);
        }
    }
}
pub fn closed(label: &str) {
    let Ok(_save) = SAVE.lock() else { return };
    let Some((mode, options)) = OPEN.lock().ok().and_then(|mut open| open.remove(label)) else {
        return;
    };
    let mut values = saved();
    values[mode] = clean(&options);
    if let Ok(root) = crate::root() {
        let _ = crate::config::atomic(&root.join("data/result-options.json"), &values);
    }
}
pub fn close_all() {
    let mut labels: Vec<String> = OPEN
        .lock()
        .map(|open| open.keys().cloned().collect())
        .unwrap_or_default();
    labels.sort();
    for label in labels {
        closed(&label);
    }
}
#[tauri::command]
pub fn result_save_options(window: WebviewWindow, options: Value) -> Result<(), String> {
    if !crate::result_windows::active(window.label()) {
        return Err("无效窗口".into());
    }
    if options["direction_locked"] == true && locked_direction(&options).is_none() {
        return Err("请先选择明确且不同的原文和译文语言，再锁定方向".into());
    }
    if let Some(immersive) = options["immersive"].as_bool() {
        crate::result_windows::set_immersive_constraints(&window, immersive)?;
    }
    patch(window.label(), &options);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previous_popup_options_restore_live_state_without_crossing_types() {
        let saved = json!({
            "translation":{"collapsed":false,"pinned":true,"scale":1.0,"library":"General"},
            "ocr_only":{"collapsed":false,"pinned":false,"scale":0.9,"library":"OCR"},
            "dynamic":{"collapsed":true,"pinned":false,"scale":1.3,"library":"Physics","dynamic_auto":true,"immersive":true}
        });
        let config = json!({"result_open_behavior":"previous"});
        let live = opening_from(&config, "dynamic", &saved);
        assert_eq!(live["dynamic_auto"], true);
        assert_eq!(live["collapsed"], true);
        assert_eq!(live["immersive"], true);
        assert_eq!(live["pinned"], false);
        assert_eq!(live["scale"], 1.3);
        assert_eq!(live["library"], "Physics");
        let translation = opening_from(&config, "ocr", &saved);
        assert_eq!(translation["library"], "General");
        assert_eq!(translation["dynamic_auto"], false);
        assert_eq!(opening_from(&config, "ocr_only", &saved)["library"], "OCR");
        let config = json!({"result_open_behavior":"defaults","result_styles":{"dynamic":{"immersive_default":true}}});
        let live = opening_from(&config, "dynamic", &saved);
        assert_eq!(live["dynamic_auto"], false);
        assert_eq!(live["scale"], 1.0);
        assert_eq!(live["pinned"], true);
        assert_eq!(live["immersive"], true);
        assert_eq!(live["library"], "__default__");
    }
    #[test]
    fn options_never_store_text_credentials_or_geometry() {
        let v = clean(
            &json!({"collapsed":true,"pinned":false,"scale":4,"clipboard":true,"dynamic_auto":true,"source":"private","key":"secret","x":1}),
        );
        assert!(v.as_object().unwrap().keys().all(|k| [
            "collapsed",
            "immersive",
            "pinned",
            "scale",
            "clipboard",
            "dynamic_auto",
            "region_visible",
            "direction_locked",
            "library"
        ]
        .contains(&k.as_str())));
        assert_eq!(v["library"], "__default__");
        assert_eq!(v["scale"], 2.0);
        assert_eq!(v["dynamic_auto"], true);
        assert_eq!(category("selection"), category("ocr"));
        assert_ne!(category("ocr_only"), category("ocr"));
        assert_eq!(
            opening(&json!({"result_open_behavior":"defaults"}), "dynamic"),
            defaults()
        );
    }
    #[test]
    fn locked_window_overrides_incoming_defaults_but_not_ocr_only() {
        let lock = clean(
            &json!({"direction_locked":true,"direction_source":"en","direction_target":"zh"}),
        );
        let mut incoming = json!({"mode":"selection","source_code":"zh","target_code":"en","source":"English 引用 text","translated":"Wrong direction"});
        apply_direction(&mut incoming, &lock);
        assert_eq!(incoming["source_code"], "en");
        assert_eq!(incoming["target_code"], "zh");
        assert_eq!(incoming["translated"], "");
        assert_eq!(incoming["pending"], true);
        incoming["mode"] = json!("ocr_only");
        incoming["source_code"] = json!("ja");
        apply_direction(&mut incoming, &lock);
        assert_eq!(incoming["source_code"], "ja");
        assert!(!clean(
            &json!({"direction_locked":true,"direction_source":"auto","direction_target":"zh"})
        )["direction_locked"]
            .as_bool()
            .unwrap());
        assert!(!clean(
            &json!({"direction_locked":true,"direction_source":"zh","direction_target":"zh"})
        )["direction_locked"]
            .as_bool()
            .unwrap());
    }
}
