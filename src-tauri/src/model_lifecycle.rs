use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    process::Child,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};
#[derive(Default)]
struct State {
    epoch: u64,
    phase: u8,
    selection: Option<Value>,
    pinned: bool,
    users: HashSet<String>,
    in_flight: usize,
    last_used: Option<Instant>,
    had_window: bool,
    last_unscoped: Option<Instant>,
    recent_gap: Option<Duration>,
    recent_uses: u8,
    load_started: Option<Instant>,
    load_cost: Duration,
}
static STATES: LazyLock<Mutex<HashMap<String, State>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static CHILDREN: LazyLock<Mutex<HashMap<String, Arc<Mutex<Child>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static OPEN_SESSIONS: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
static CLEANUP: (Mutex<()>, std::sync::Condvar) = (Mutex::new(()), std::sync::Condvar::new());
pub fn wake_cleanup() { CLEANUP.1.notify_one(); }
pub fn start_cleanup() {
    std::thread::spawn(|| loop {
        crate::inference::release_automatic_models();
        let guard = CLEANUP.0.lock().unwrap();
        let _waited = CLEANUP.1.wait_timeout(guard, Duration::from_secs(5));
    });
}
pub fn session_opened(label: &str) {
    OPEN_SESSIONS.lock().unwrap().insert(label.into());
}
pub fn session_closed(label: &str) {
    let mut sessions = OPEN_SESSIONS.lock().unwrap();
    sessions.remove(label);
    for state in STATES.lock().unwrap().values_mut() { state.users.remove(label); }
    drop(sessions);
    wake_cleanup();
}
pub struct Use<'a> { key: &'a str, ticket: u64, unscoped: bool }
impl Use<'_> { pub fn ticket(&self) -> u64 { self.ticket } }
pub fn begin_use<'a>(key: &'a str, session: Option<&str>) -> Result<Use<'a>, String> {
    let sessions = OPEN_SESSIONS.lock().map_err(|_| "模型状态锁定")?;
    if session.is_some_and(|label| !sessions.contains(label)) { return Err("翻译小窗已关闭".into()); }
    let mut states = STATES.lock().map_err(|_| "模型状态锁定")?;
    let state = states.entry(key.into()).or_default();
    observe_use(state, Instant::now());
    state.in_flight += 1;
    state.last_used = Some(Instant::now());
    if let Some(label) = session { state.users.insert(label.into()); state.had_window = true; }
    Ok(Use { key, ticket: state.epoch, unscoped: session.is_none() })
}
impl Drop for Use<'_> {
    fn drop(&mut self) {
        if let Ok(mut states) = STATES.lock() {
            if let Some(state) = states.get_mut(self.key).filter(|s| s.epoch == self.ticket) {
                state.in_flight = state.in_flight.saturating_sub(1);
                state.last_used = Some(Instant::now());
                if self.unscoped { state.last_unscoped = state.last_used; }
            }
        }
        wake_cleanup();
    }
}
pub fn pin(key: &str, ticket: u64) {
    if let Ok(mut states) = STATES.lock() {
        let state = states.entry(key.into()).or_default();
        if state.epoch == ticket { state.pinned = true; }
    }
}
fn observe_use(state: &mut State, now: Instant) {
    if state.in_flight != 0 { return; }
    let gap = state.last_used.map(|last| now.saturating_duration_since(last));
    if gap.is_none_or(|gap| gap > Duration::from_secs(600)) {
        state.recent_uses = 1;
        state.recent_gap = None;
    } else if let Some(gap) = gap {
        state.recent_uses = state.recent_uses.saturating_add(1);
        state.recent_gap = Some(Duration::from_secs(state.recent_gap.map(|old| (old.as_secs()*3+gap.as_secs())/4).unwrap_or(gap.as_secs())));
    }
}
// O(1), process-local history only. Fixed minute values never use this heuristic.
fn automatic_idle(state: &State, memory: Option<(u64,u64)>) -> Duration {
    let mut seconds = 300u64;
    if let Some(gap) = state.recent_gap {
        if state.recent_uses >= 3 && gap.as_secs() <= 120 { seconds = 600; }
        if (120..=600).contains(&gap.as_secs()) { seconds = seconds.max(gap.as_secs()*2); }
    }
    seconds = seconds.max(state.load_cost.as_secs().min(150)*6).clamp(30,900);
    if let Some((total,available)) = memory.filter(|(total,_)|*total>0) {
        let mib=available/1024/1024;
        let percent=(available as f64/total as f64)*100.;
        seconds=if mib<512 || percent<5. {30} else if mib<1024 || percent<15. {60} else if mib<2048 || percent<25. {seconds.min(180)} else {seconds};
    }
    Duration::from_secs(seconds)
}
fn release_due(state: &State, policy: &str, idle: Duration, now: Instant) -> bool {
    if state.pinned || state.in_flight != 0 || state.phase != 2 || state.last_used.is_none() { return false; }
    match policy {
        "app" => false,
        "request" => true,
        "window" if state.had_window => state.users.is_empty() && state.last_unscoped.is_none_or(|last| now.saturating_duration_since(last) >= idle),
        _ => state.last_used.is_some_and(|last| now.saturating_duration_since(last) >= idle),
    }
}
// The inference slot is held by the caller: a newly started request cannot reuse a server being stopped.
pub fn claim_automatic_release(key: &str, config: &Value) -> bool {
    let mut states = STATES.lock().unwrap();
    let Some(state) = states.get_mut(key) else { return false };
    let (policy, minutes) = release_settings(key, config);
    let idle = if minutes == 0 {automatic_idle(state,crate::hymt_models::physical_memory())} else {Duration::from_secs(minutes*60)};
    if !release_due(state, policy, idle, Instant::now()) { return false; }
    let next = state.epoch + 1;
    *state = State { epoch: next, recent_gap:state.recent_gap, recent_uses:state.recent_uses, load_cost:state.load_cost, last_used:state.last_used, ..State::default() };
    drop(states);
    changed();
    true
}
fn release_settings<'a>(key: &str, config: &'a Value) -> (&'a str, u64) {
    let ocr = matches!(key, "ocr" | "easyocr" | "windowsocr" | "tesseract" | "paddleocr");
    let policy = if ocr { "ocr_model_release_policy" } else { "model_release_policy" };
    let minutes = if ocr { "ocr_model_idle_minutes" } else { "model_idle_minutes" };
    (config[policy].as_str().unwrap_or("window"), config[minutes].as_u64().unwrap_or(5).min(60))
}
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
    if updated { state.load_started = Some(Instant::now()); }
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
            if let Some(started) = state.load_started.take() {
                if success {
                    let cost=started.elapsed().min(Duration::from_secs(150));
                    state.load_cost=if state.load_cost.is_zero(){cost}else{Duration::from_secs((state.load_cost.as_secs()*3+cost.as_secs())/4)};
                }
            }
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
                    s.load_started = None;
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
pub fn owns(key:&str,child:&Arc<Mutex<Child>>)->bool {
    CHILDREN.lock().ok().and_then(|map|map.get(key).cloned()).is_some_and(|current|Arc::ptr_eq(&current,child))
}
pub fn cancel(key: &str) {
    if let Ok(mut states) = STATES.lock() {
        let s = states.entry(key.into()).or_default();
        s.epoch += 1;
        s.phase = 0;
        s.selection = None;
        s.pinned = false;
        s.users.clear();
        s.in_flight = 0;
        s.last_used = None;
        s.had_window = false;
        s.last_unscoped = None;
        s.recent_gap = None;
        s.recent_uses = 0;
        s.load_started = None;
        s.load_cost = Duration::ZERO;
    }
    let child = CHILDREN.lock().ok().and_then(|c| c.get(key).cloned());
    if let Some(child) = child {
        stop(&child);
    }
    crate::native_ocr::unload(key);
    changed();
}
pub fn cancel_all() {
    let keys = CHILDREN
        .lock()
        .map(|c| c.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    for key in keys.into_iter().chain(["windowsocr".into(), "tesseract".into()]) {
        cancel(&key);
    }
}
pub fn snapshot() -> Value {
    let mut result = json!({});
    for key in ["hymt", "hymt3", "argos", "ocr", "easyocr", "windowsocr", "tesseract", "paddleocr"] {
        let phase = STATES
            .lock()
            .ok()
            .and_then(|s| s.get(key).map(|s| s.phase))
            .unwrap_or(0);
        let alive = phase == 2
            && (crate::native_ocr::loaded(key) || CHILDREN
                .lock()
                .ok()
                .and_then(|c| c.get(key).cloned())
                .is_some_and(|c| {
                    c.try_lock()
                        .map(|mut c| c.try_wait().ok().flatten().is_none())
                        .unwrap_or(true)
                }));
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
    result["paddleocr_active"] = active_selection("paddleocr").unwrap_or(Value::Null);
    if let Ok(config) = crate::config::read() {
        for engine in ["hymt", "hymt3"] {
            result[format!("{engine}_installation")] = crate::hymt_models::installation_for(&config, engine);
        }
    }
    result
}
pub fn set_selection(key: &str, ticket: u64, config: &Value) -> Result<(), String> {
    set_profile(key,ticket,selection_metadata(config))
}
pub fn set_profile(key: &str, ticket: u64, selected: Value) -> Result<(), String> {
    let mut states = STATES.lock().map_err(|_| "模型状态锁定")?;
    let state = states.entry(key.into()).or_default();
    if state.epoch != ticket {
        return Err("已取消加载".into());
    }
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
    } else if key=="paddleocr" {
        crate::paddleocr_vl::run(json!({"action":"warmup","load_epoch":ticket})).map(|_|())
    } else if ["windowsocr", "tesseract"].contains(&key) {
        crate::native_ocr::warm(key, source, ticket)
    } else {
        crate::inference::runtime(key, json!({"action":"warmup","engine":key,"source":source,"target":target,"load_epoch":ticket})).map(|_| ())
    };
    finish(key, ticket, result.is_ok());
    // Preheat can fail after weights have been allocated. Do not leave an
    // unreported GPU worker behind when loading/compilation was cancelled.
    if result.is_err() && valid(key, ticket) { cancel(key); }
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
    if !["hymt", "hymt3", "argos", "ocr", "easyocr", "windowsocr", "tesseract", "paddleocr"].contains(&engine.as_str()) {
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
    pin(&engine, ticket);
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
    fn automatic_idle_adapts_to_usage_cost_and_memory_with_bounds() {
        use super::*;
        let healthy=Some((16*1024u64.pow(3),8*1024u64.pow(3)));
        let mut state=State::default();
        assert_eq!(automatic_idle(&state,None),Duration::from_secs(300));
        state.recent_uses=4;state.recent_gap=Some(Duration::from_secs(20));
        assert_eq!(automatic_idle(&state,healthy),Duration::from_secs(600));
        state.recent_uses=2;state.recent_gap=Some(Duration::from_secs(480));
        assert_eq!(automatic_idle(&state,healthy),Duration::from_secs(900));
        state.recent_gap=None;state.load_cost=Duration::from_secs(120);
        assert_eq!(automatic_idle(&state,healthy),Duration::from_secs(720));
        assert_eq!(automatic_idle(&state,Some((16*1024u64.pow(3),128*1024u64.pow(2)))),Duration::from_secs(30));
        assert_eq!(automatic_idle(&state,Some((16*1024u64.pow(3),1024u64.pow(3)))),Duration::from_secs(60));
        assert_eq!(automatic_idle(&state,Some((16*1024u64.pow(3),3*1024u64.pow(3)))),Duration::from_secs(180));
        state.pinned=true;state.phase=2;state.last_used=Some(Instant::now()-Duration::from_secs(1000));
        assert!(!release_due(&state,"idle",automatic_idle(&state,healthy),Instant::now()));
    }
    #[test]
    fn automatic_history_counts_bursts_and_survives_a_soft_release() {
        use super::*;
        let now=Instant::now();let mut state=State::default();
        observe_use(&mut state,now);state.last_used=Some(now);
        observe_use(&mut state,now+Duration::from_secs(10));
        state.in_flight=1;observe_use(&mut state,now+Duration::from_secs(11));
        assert_eq!(state.recent_uses,2);
        state.in_flight=0;observe_use(&mut state,now+Duration::from_secs(700));assert_eq!(state.recent_uses,1);
        let key="test-automatic-idle-zero";let usage=begin_use(key,None).unwrap();finish(key,usage.ticket(),true);drop(usage);
        assert!(!claim_automatic_release(key,&serde_json::json!({"model_release_policy":"idle","model_idle_minutes":0})),"Zero selects automatic timing, not immediate eviction");
        assert!(claim_automatic_release(key,&serde_json::json!({"model_release_policy":"request"})));
        assert_eq!(STATES.lock().unwrap()[key].recent_uses,1);
        assert!(STATES.lock().unwrap()[key].last_used.is_some());
        assert_eq!(release_settings("ocr",&serde_json::json!({"ocr_model_idle_minutes":0})),("window",0));
        cancel(key);
    }
    #[test]
    fn translation_and_ocr_policies_are_independent() {
        use super::*;
        let config=serde_json::json!({"model_release_policy":"app","model_idle_minutes":7,"ocr_model_release_policy":"request","ocr_model_idle_minutes":2});
        for key in ["hymt","hymt3","argos"] { assert_eq!(release_settings(key,&config),("app",7)); }
        for key in ["ocr","easyocr","windowsocr","tesseract","paddleocr"] { assert_eq!(release_settings(key,&config),("request",2)); }
        let translation=begin_use("argos",None).unwrap();let ocr=begin_use("ocr",None).unwrap();
        finish("argos",translation.ticket(),true);finish("ocr",ocr.ticket(),true);
        drop(translation);drop(ocr);
        assert!(claim_automatic_release("ocr",&config));
        assert!(!claim_automatic_release("argos",&config));
        assert!(resident("argos"));cancel("argos");
    }
    #[test]
    fn release_policies_protect_busy_pinned_and_shared_models() {
        use super::*;
        let now=Instant::now();let idle=Duration::from_secs(300);
        let mut state=State { phase:2,last_used:Some(now-idle),had_window:true,..State::default() };
        for policy in ["window","idle","request"] { assert!(release_due(&state,policy,idle,now)); }
        assert!(!release_due(&state,"app",idle,now));
        state.users.insert("result-one".into());
        assert!(!release_due(&state,"window",idle,now));
        state.last_used=Some(now);
        assert!(!release_due(&state,"idle",idle,now));
        state.in_flight=1;
        assert!(!release_due(&state,"request",idle,now));
        state.in_flight=0;state.pinned=true;
        for policy in ["window","idle","request","app"] { assert!(!release_due(&state,policy,idle,now)); }
    }
    #[test]
    fn last_window_release_waits_for_the_final_inference() {
        use super::*;
        let key="test-retained-shared";let config=serde_json::json!({"model_release_policy":"window"});
        session_opened("retained-window-a");session_opened("retained-window-b");
        let a=begin_use(key,Some("retained-window-a")).unwrap();
        finish(key,a.ticket(),true);drop(a);
        let b=begin_use(key,Some("retained-window-b")).unwrap();
        session_closed("retained-window-a");
        assert!(!claim_automatic_release(key,&config));
        session_closed("retained-window-b");
        assert!(!claim_automatic_release(key,&config));
        assert!(begin_use(key,Some("retained-window-a")).is_err());
        drop(b);
        assert!(claim_automatic_release(key,&config));
        assert!(!resident(key));
    }
    #[test]
    fn main_page_use_gets_an_idle_grace_even_after_a_popup_closes() {
        use super::*;
        let now=Instant::now();let idle=Duration::from_secs(300);
        let state=State {phase:2,had_window:true,last_used:Some(now),last_unscoped:Some(now),..State::default()};
        assert!(!release_due(&state,"window",idle,now));
        assert!(release_due(&state,"window",idle,now+idle));
    }
    #[test]
    fn manual_load_is_exempt_and_a_canceled_lease_cannot_own_the_next_load() {
        use super::*;
        let key="test-retained-pinned";let old=begin_use(key,None).unwrap();
        cancel(key);let next=begin_use(key,None).unwrap();finish(key,next.ticket(),true);
        drop(old);drop(next);pin(key,epoch(key));
        assert!(!claim_automatic_release(key,&serde_json::json!({"model_release_policy":"request"})));
        cancel(key);assert!(!resident(key));
    }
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
