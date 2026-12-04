use serde_json::{json, Value};
use std::{
    collections::HashMap,
    process::Child,
    sync::{Arc, LazyLock, Mutex},
};
#[derive(Default)]
struct State {
    epoch: u64,
    phase: u8,
    selection: Option<Value>,
}
static STATES: LazyLock<Mutex<HashMap<String, State>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static CHILDREN: LazyLock<Mutex<HashMap<String, Arc<Mutex<Child>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
fn changed() {
    use tauri::Emitter;
    if let Some(app) = crate::system::APP.get() {
        let _ = app.emit("model-state-changed", ());
    }
}
pub fn epoch(key: &str) -> u64 {
    STATES.lock().unwrap().entry(key.into()).or_default().epoch
}
pub fn valid(key: &str, ticket: u64) -> bool {
    epoch(key) == ticket
}
pub fn loading(key: &str, ticket: u64) -> Result<(), String> {
    let mut states = STATES.lock().map_err(|_| "模型状态锁定")?;
    let state = states.entry(key.into()).or_default();
    if state.epoch != ticket {
        return Err("已取消加载".into());
    }
    let updated = state.phase != 2 && state.phase != 1;
    if state.phase != 2 {
        state.phase = 1;
    }
    drop(states);
    if updated {
        changed();
    }
    Ok(())
}
pub fn finish(key: &str, ticket: u64, success: bool) {
    let mut updated = false;
    if let Ok(mut states) = STATES.lock() {
        let state = states.entry(key.into()).or_default();
        if state.epoch == ticket {
            let phase = if success { 2 } else { 0 };
            updated = state.phase != phase;
            state.phase = phase;
        }
    }
    if updated {
        changed();
    }
}
pub struct Activity<'a> {
    pub key: &'a str,
    pub ticket: u64,
    pub phase: u8,
}
impl Drop for Activity<'_> {
    fn drop(&mut self) {
        let mut updated = false;
        if let Ok(mut states) = STATES.lock() {
            if let Some(s) = states.get_mut(self.key) {
                if s.epoch == self.ticket && s.phase == self.phase {
                    s.phase = 0;
                    s.selection = None;
                    updated = true;
                }
            }
        }
        if updated {
            changed();
        }
    }
}
// Temporary CLI inference is observable, but must never count as a resident server.
pub fn on_demand<'a>(key: &'a str, ticket: u64, config: &Value) -> Result<Activity<'a>, String> {
    {
        let mut states = STATES.lock().map_err(|_| "模型状态锁定")?;
        let state = states.entry(key.into()).or_default();
        if state.epoch != ticket {
            return Err("已取消加载".into());
        }
        state.phase = 3;
        state.selection = Some(selection_metadata(config));
    }
    changed();
    Ok(Activity { key, ticket, phase: 3 })
}
pub fn resident(key: &str) -> bool {
    STATES
        .lock()
        .ok()
        .and_then(|s| s.get(key).map(|s| matches!(s.phase, 1 | 2)))
        .unwrap_or(false)
}
pub fn track(key: &str, child: Child, ticket: u64) -> Result<Arc<Mutex<Child>>, String> {
    let child = Arc::new(Mutex::new(child));
    CHILDREN
        .lock()
        .map_err(|_| "模型进程锁定")?
        .insert(key.into(), child.clone());
    if !valid(key, ticket) {
        stop(&child);
        return Err("已取消加载".into());
    }
    Ok(child)
}
pub fn stop(child: &Arc<Mutex<Child>>) {
    if let Ok(mut c) = child.lock() {
        let _ = c.kill();
        let _ = c.wait();
    }
}
pub fn cancel(key: &str) {
    if let Ok(mut states) = STATES.lock() {
        let s = states.entry(key.into()).or_default();
        s.epoch += 1;
        s.phase = 0;
        s.selection = None;
    }
    let child = CHILDREN.lock().ok().and_then(|c| c.get(key).cloned());
    if let Some(child) = child {
        stop(&child);
    }
    changed();
}
pub fn cancel_all() {
    let keys = CHILDREN
        .lock()
        .map(|c| c.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    for key in keys {
        cancel(&key);
    }
}
pub fn snapshot() -> Value {
    let mut result = json!({});
    for key in ["hymt", "hymt3", "argos", "ocr", "easyocr"] {
        let phase = STATES
            .lock()
            .ok()
            .and_then(|s| s.get(key).map(|s| s.phase))
            .unwrap_or(0);
        let alive = phase == 2
            && CHILDREN
                .lock()
                .ok()
                .and_then(|c| c.get(key).cloned())
                .is_some_and(|c| {
                    c.try_lock()
                        .map(|mut c| c.try_wait().ok().flatten().is_none())
                        .unwrap_or(true)
                });
        result[key] = json!(if phase == 3 {
            "running"
        } else if phase == 1 {
            "loading"
        } else if phase == 2 && alive {
            "loaded"
        } else {
            "unloaded"
        });
    }
    result["hymt_active"] = active_selection("hymt").unwrap_or(Value::Null);
    result["hymt3_active"] = active_selection("hymt3").unwrap_or(Value::Null);
    result
}
pub fn set_selection(key: &str, ticket: u64, config: &Value) -> Result<(), String> {
    let mut states = STATES.lock().map_err(|_| "模型状态锁定")?;
    let state = states.entry(key.into()).or_default();
    if state.epoch != ticket {
        return Err("已取消加载".into());
    }
    let selected = selection_metadata(config);
    let updated = state.selection.as_ref() != Some(&selected);
    state.selection = Some(selected);
    drop(states);
    if updated {
        changed();
    }
    Ok(())
}
fn selection_metadata(config: &Value) -> Value {
    json!({"hymt_model_id":config["hymt_model_id"],"hymt_device":config["hymt_device"],"hymt_cpu_threads":config["hymt_cpu_threads"]})
}
pub fn active_selection(key: &str) -> Option<Value> {
    let (phase, selection) = STATES
        .lock()
        .ok()
        .and_then(|states| states.get(key).map(|s| (s.phase, s.selection.clone())))?;
    if phase == 0 {
        return None;
    }
    if phase == 2 {
        let child = CHILDREN.lock().ok()?.get(key).cloned()?;
        if let Ok(mut child) = child.try_lock() {
            if child.try_wait().ok()?.is_some() {
                return None;
            }
        };
    }
    selection
}
pub fn warm(key: &str, source: &str, target: &str, ticket: u64) -> Result<(), String> {
    loading(key, ticket)?;
    let result = if crate::hymt_models::is_local(key) {
        crate::inference::warm_hymt_for(key, ticket)
    } else {
        crate::inference::runtime(key, json!({"action":"warmup","engine":key,"source":source,"target":target,"load_epoch":ticket})).map(|_| ())
    };
    finish(key, ticket, result.is_ok());
    result
}
#[tauri::command]
pub async fn model_states() -> Value {
    tauri::async_runtime::spawn_blocking(snapshot)
        .await
        .unwrap_or(json!({}))
}
#[tauri::command]
pub async fn model_control(
    engine: String,
    action: String,
    source: String,
    target: String,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        model_control_blocking(engine, action, source, target)
    })
    .await
    .map_err(|e| e.to_string())?
}
fn model_control_blocking(
    engine: String,
    action: String,
    source: String,
    target: String,
) -> Result<Value, String> {
    if !["hymt", "hymt3", "argos", "ocr", "easyocr"].contains(&engine.as_str()) {
        return Err("此引擎无需常驻模型".into());
    }
    if action == "unload" || action == "cancel" {
        cancel(&engine);
        return Ok(snapshot());
    }
    if action != "load"
        || !crate::providers::language_exists(&source)
        || !crate::providers::language_exists(&target)
    {
        return Err("模型操作或语言无效".into());
    }
    let ticket = epoch(&engine);
    let selection = if crate::hymt_models::is_local(&engine) {
        let selected = crate::hymt_models::profile(&crate::config::read()?, &engine);
        if active_selection(&engine).is_some_and(|active| {
            crate::hymt_models::fingerprint(&active) != crate::hymt_models::fingerprint(&selected)
        }) {
            return Err("请先释放当前模型，再加载所选模型".into());
        }
        Some(selected)
    } else {
        None
    };
    loading(&engine, ticket)?;
    {
        if let Some(selection) = selection {
            let result = crate::inference::warm_hymt_selection(ticket, &selection);
            finish(&engine, ticket, result.is_ok());
            result
        } else {
            warm(&engine, &source, &target, ticket)
        }
    }?;
    Ok(snapshot())
}
#[cfg(test)]
mod tests {
    #[test]
    fn on_demand_selection_is_visible_without_becoming_resident() {
        let key = "test-on-demand-selection";
        let ticket = super::epoch(key);
        let mut c = crate::config::defaults();
        c["hymt_model_id"] = serde_json::json!("mt3-7b-iq2");
        c["hymt_device"] = serde_json::json!("Vulkan0");
        {
            let _activity = super::on_demand(key, ticket, &c).unwrap();
            assert!(!super::resident(key));
            let active = super::active_selection(key).unwrap();
            assert_eq!(active["hymt_device"], "Vulkan0");
            assert_eq!(active["hymt_model_id"], "mt3-7b-iq2");
            assert_eq!(active.as_object().unwrap().len(), 3);
        }
        assert!(super::active_selection(key).is_none());
        assert!(!super::resident(key));
    }
    #[test]
    fn canceled_on_demand_guard_cannot_clear_a_new_load() {
        let key = "test-on-demand-cancel";
        let c = crate::config::defaults();
        let old_ticket = super::epoch(key);
        let activity = super::on_demand(key, old_ticket, &c).unwrap();
        super::cancel(key);
        let new_ticket = super::epoch(key);
        super::loading(key, new_ticket).unwrap();
        super::set_selection(key, new_ticket, &c).unwrap();
        drop(activity);
        assert!(super::resident(key));
        assert!(super::active_selection(key).is_some());
        assert!(super::on_demand(key, old_ticket, &c).is_err());
        super::cancel(key);
    }
    #[test]
    fn status_does_not_wait_for_a_busy_process_handle() {
        use crate::system::DesktopCommandExt;
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--help")
            .background()
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let key = "hymt";
        let ticket = super::epoch(key);
        super::loading(key, ticket).unwrap();
        super::set_selection(key,ticket,&serde_json::json!({"hymt_model_id":"fixture","hymt_device":"cpu","hymt_cpu_threads":1})).unwrap();
        let child = super::track(key, child, ticket).unwrap();
        super::finish(key, ticket, true);
        let locked = child.lock().unwrap();
        let start = std::time::Instant::now();
        let snapshot = super::snapshot();
        assert_eq!(snapshot["hymt"], "loaded");
        assert!(start.elapsed() < std::time::Duration::from_millis(200));
        drop(locked);
        super::cancel(key);
    }
    #[test]
    fn canceled_load_cannot_publish_late_success() {
        let key = "test-cancel";
        let ticket = super::epoch(key);
        super::loading(key, ticket).unwrap();
        super::cancel(key);
        super::finish(key, ticket, true);
        assert!(!super::resident(key));
        assert!(super::loading(key, ticket).is_err());
    }
    #[test]
    fn canceling_one_generation_preserves_the_other_pending_selection() {
        let old_key = "test-hymt15-isolation";
        let new_key = "test-hymt3-isolation";
        let old_ticket = super::epoch(old_key);
        let new_ticket = super::epoch(new_key);
        let c = crate::config::defaults();
        for (key, ticket, engine) in [
            (old_key, old_ticket, "hymt"),
            (new_key, new_ticket, "hymt3"),
        ] {
            super::loading(key, ticket).unwrap();
            super::set_selection(key, ticket, &crate::hymt_models::profile(&c, engine)).unwrap();
        }
        super::cancel(new_key);
        assert!(super::valid(old_key, old_ticket));
        assert_eq!(
            super::active_selection(old_key).unwrap()["hymt_model_id"],
            "1.8b-q4_k_m"
        );
        assert!(!super::valid(new_key, new_ticket));
        assert!(super::active_selection(new_key).is_none());
        super::cancel(old_key);
    }
    #[test]
    fn selection_metadata_is_separate_and_excludes_private_settings() {
        let key = "test-active-selection";
        let ticket = super::epoch(key);
        super::loading(key, ticket).unwrap();
        let mut c = crate::config::defaults();
        c["private_text"] = serde_json::json!("must not leak");
        super::set_selection(key, ticket, &c).unwrap();
        let active = super::active_selection(key).unwrap();
        assert_eq!(active.as_object().unwrap().len(), 3);
        assert_eq!(active["hymt_model_id"], "1.8b-q4_k_m");
        assert!(super::valid(key, ticket));
        super::cancel(key);
        assert!(super::active_selection(key).is_none());
        assert!(super::set_selection(key, ticket, &c).is_err());
    }
}
