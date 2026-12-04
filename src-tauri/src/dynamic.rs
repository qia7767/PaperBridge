//! Region monitoring and inference run off the UI thread, one cycle at a time.
use serde_json::{json, Value};
use std::{
    hash::{Hash, Hasher},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Region {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}
struct Options {
    region: Region,
    source: String,
    target: String,
    engine: String,
    last_edit: Instant,
}
struct Session {
    label: String,
    region_label: String,
    stop: AtomicBool,
    paused: AtomicBool,
    manual_requested: AtomicU8,
    manual_active: AtomicBool,
    visible: AtomicBool,
    ready: AtomicBool,
    confirmed: AtomicBool,
    epoch: AtomicU64,
    interval: AtomicU64,
    options: Mutex<Options>,
    phase: Mutex<String>,
    owner: Mutex<Option<u32>>,
    activity: AtomicU64,
}
static SESSIONS: std::sync::LazyLock<Mutex<std::collections::HashMap<String, Arc<Session>>>> =
    std::sync::LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));
static ACTIVITY: AtomicU64 = AtomicU64::new(1);
fn sessions() -> Vec<Arc<Session>> {
    let mut values = SESSIONS
        .lock()
        .map(|v| {
            v.values()
                .filter(|s| !s.stop.load(Ordering::Acquire))
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    values.sort_by_key(|s| s.activity.load(Ordering::Acquire));
    values
}
fn latest() -> Option<Arc<Session>> {
    sessions().pop()
}
fn for_label(label: &str) -> Result<Arc<Session>, String> {
    SESSIONS
        .lock()
        .map_err(|_| "实时翻译状态锁定")?
        .values()
        .find(|s| (s.label == label || s.region_label == label) && !s.stop.load(Ordering::Acquire))
        .cloned()
        .ok_or("实时翻译未启动".into())
}
pub fn focused(label: &str) {
    if let Ok(s) = for_label(label) {
        s.activity
            .store(ACTIVITY.fetch_add(1, Ordering::AcqRel), Ordering::Release);
    }
}
pub fn selection_target() -> Option<String> {
    (crate::config::read().ok()?["reuse_dynamic_window"] != false)
        .then(|| latest().map(|s| s.label.clone()))
        .flatten()
}

static LAST_REGION: Mutex<Option<Region>> = Mutex::new(None);
static REGION_SAVE: Mutex<()> = Mutex::new(());
fn remember_region(region: Region) {
    if let Ok(mut last) = LAST_REGION.lock() {
        *last = Some(region);
    }
    std::thread::spawn(move || {
        let _guard = REGION_SAVE.lock();
        if LAST_REGION.lock().ok().and_then(|v| *v) != Some(region) {
            return;
        }
        if let Ok(root) = crate::root() {
            let _ = crate::config::atomic(&root.join("data/dynamic-region.json"), &json!(region));
        }
    });
}
fn previous_region() -> Option<Region> {
    LAST_REGION.lock().ok().and_then(|r| *r).or_else(|| {
        let bytes = std::fs::read(crate::root().ok()?.join("data/dynamic-region.json")).ok()?;
        serde_json::from_slice::<Region>(&bytes).ok().filter(|r| {
            (8..=16384).contains(&r.width)
                && (8..=16384).contains(&r.height)
                && r.x.abs_diff(0) <= 1_000_000
                && r.y.abs_diff(0) <= 1_000_000
        })
    })
}
fn opening_flags(direct: bool, automatic: bool, first: bool) -> (bool, bool) {
    (automatic, !direct && first)
}
pub fn open_idle(app: &tauri::AppHandle) -> Result<(), String> {
    if let Some(s) = selection_target().and_then(|label| for_label(&label).ok()) {
        if let Some(w) = app.get_webview_window(&s.label) {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return Ok(());
        }
    }
    let c = crate::config::read()?;
    let r = previous_region().unwrap_or(Region {
        x: 80,
        y: 80,
        width: 0,
        height: 0,
    });
    start_inner(
        app,
        crate::capture::Frame {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
            pixels: vec![],
        },
        c["dynamic_source_language"].as_str().unwrap_or("en"),
        c["dynamic_target_language"].as_str().unwrap_or("zh"),
        None,
        true,
    )
}
fn state(s: &Session) -> Value {
    let o = s.options.lock().unwrap();
    json!({"id":s.label,"paused":s.paused.load(Ordering::Acquire),"has_region":s.confirmed.load(Ordering::Acquire),"region_visible":s.visible.load(Ordering::Acquire),"manual_pending":s.manual_requested.load(Ordering::Acquire)!=0,"manual_busy":s.manual_active.load(Ordering::Acquire),"interval":s.interval.load(Ordering::Acquire),"phase":s.phase.lock().unwrap().clone(),"owner_bound":s.owner.lock().is_ok_and(|owner| owner.is_some()),"source":o.source,"target":o.target,"engine":o.engine,"region":{"x":o.region.x,"y":o.region.y,"width":o.region.width,"height":o.region.height}})
}
fn phase(app: &tauri::AppHandle, s: &Session, text: &str) {
    {
        let mut phase = s.phase.lock().unwrap();
        if *phase == text {
            return;
        }
        *phase = text.into();
    }
    let _ = app.emit_to(&s.label, "dynamic-state", state(s));
}
pub fn ocr_engine_changed(label: &str) {
    if let Ok(s) = for_label(label) {
        if s.label == label {
            s.epoch.fetch_add(1, Ordering::AcqRel);
        }
    }
}
pub fn interval_changed(interval: u64) {
    for s in sessions() {
        s.interval
            .store(interval.clamp(500, 60000), Ordering::Release);
        s.epoch.fetch_add(1, Ordering::AcqRel);
    }
}
fn current(s: &Session, ticket: u64) -> bool {
    !s.stop.load(Ordering::Acquire)
        && (!s.paused.load(Ordering::Acquire) || s.manual_active.load(Ordering::Acquire))
        && (s.manual_requested.load(Ordering::Acquire) == 0
            || s.manual_active.load(Ordering::Acquire))
        && s.epoch.load(Ordering::Acquire) == ticket
}
fn stop_session(app: &tauri::AppHandle, label: &str) -> bool {
    let old = SESSIONS.lock().ok().and_then(|mut map| map.remove(label));
    if let Some(s) = old {
        NATIVE_REGION_DRAGS.lock().unwrap().remove(&s.region_label);
        if s.confirmed.load(Ordering::Acquire) {
            remember_region(s.options.lock().unwrap().region);
        }
        crate::result_options::closed(&s.label);
        s.stop.store(true, Ordering::Release);
        s.epoch.fetch_add(1, Ordering::AcqRel);
        crate::translation_context::clear(&s.label);
        for label in [&s.label, &s.region_label] {
            if let Some(w) = app.get_webview_window(label) {
                crate::result_windows::save_webview_geometry(&w);
                let _ = w.close();
            }
        }
        true
    } else {
        false
    }
}
pub fn stop(app: &tauri::AppHandle) -> bool {
    let all = sessions();
    for s in &all {
        stop_session(app, &s.label);
    }
    !all.is_empty()
}
pub fn window_closed(app: &tauri::AppHandle, label: &str) {
    let Ok(s) = for_label(label) else { return };
    if label == s.label {
        stop_session(app, label);
    } else if label == s.region_label {
        NATIVE_REGION_DRAGS.lock().unwrap().remove(&s.region_label);
        s.visible.store(false, Ordering::Release);
        s.ready.store(false, Ordering::Release);
        crate::result_options::patch(&s.label, &json!({"region_visible":false}));
        phase(app, &s, "选区已隐藏");
    }
}
#[cfg(feature = "test-harness")]
pub fn start(
    app: &tauri::AppHandle,
    frame: crate::capture::Frame,
    source: &str,
    target: &str,
    owner: Option<(u32, u32)>,
) -> Result<(), String> {
    start_at(app, frame, source, target, owner, None)
}
pub fn start_at(
    app: &tauri::AppHandle,
    frame: crate::capture::Frame,
    source: &str,
    target: &str,
    owner: Option<(u32, u32)>,
    reuse: Option<&str>,
) -> Result<(), String> {
    if let Some(s) = reuse.and_then(|label| for_label(label).ok()) {
        let mut o = s.options.lock().map_err(|_| "实时翻译状态锁定")?;
        o.region = Region {
            x: frame.x,
            y: frame.y,
            width: frame.width,
            height: frame.height,
        };
        // Re-selecting the region changes only the region, not this window's controls.
        o.last_edit = Instant::now();
        drop(o);
        *s.owner.lock().unwrap() = owner
            .filter(|(_, pid)| *pid != std::process::id())
            .map(|(_, pid)| pid);
        s.confirmed.store(true, Ordering::Release);
        s.epoch.fetch_add(1, Ordering::AcqRel);
        if crate::config::read()?["dynamic_initial_translate"] == true {
            request_manual(app, &s, false);
        }
        move_region(app, &s);
        focused(&s.label);
        if let Some(w) = app.get_webview_window(&s.label) {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
        phase(app, &s, "识别区域已更新");
        return Ok(());
    }
    start_inner(app, frame, source, target, owner, false)
}
fn move_region(app: &tauri::AppHandle, s: &Arc<Session>) {
    let app = app.clone();
    let s = s.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Some(w) = app.get_webview_window(&s.region_label) {
            s.ready.store(false, Ordering::Release);
            let r = s.options.lock().unwrap().region;
            let pad = (8.0 * w.scale_factor().unwrap_or(1.0)).round() as i32;
            let _ = w.set_position(tauri::PhysicalPosition::new(r.x - pad, r.y - pad));
            let _ = w.set_size(tauri::PhysicalSize::new(
                r.width + 2 * pad as u32,
                r.height + 2 * pad as u32,
            ));
            s.ready.store(true, Ordering::Release);
        }
    });
}
fn request_manual(app: &tauri::AppHandle, s: &Arc<Session>, force: bool) {
    if force {
        crate::translation_context::clear(&s.label);
    }
    s.manual_requested
        .store(if force { 2 } else { 1 }, Ordering::Release);
    s.epoch.fetch_add(1, Ordering::AcqRel);
    phase(app, s, "等待立即翻译");
    let _ = app.emit_to(&s.label, "dynamic-state", state(s));
}
fn scoped_sessions(all: bool) -> Vec<Arc<Session>> {
    let values = sessions();
    if all {
        values
    } else {
        values.into_iter().rev().take(1).collect()
    }
}
pub fn capture_now(app: &tauri::AppHandle) -> Result<(), String> {
    let c = crate::config::read()?;
    let mut targets = scoped_sessions(c["dynamic_capture_scope"] == "all");
    if targets.is_empty() {
        if previous_region().is_none() {
            return crate::capture::show_dynamic_now(app, None);
        }
        open_idle(app)?;
        targets = scoped_sessions(false);
    }
    for s in targets {
        if s.confirmed.load(Ordering::Acquire) {
            request_manual(app, &s, false);
        } else {
            crate::capture::show_dynamic_now(app, Some(s.label.clone()))?;
        }
    }
    Ok(())
}
fn start_inner(
    app: &tauri::AppHandle,
    frame: crate::capture::Frame,
    source: &str,
    target: &str,
    owner: Option<(u32, u32)>,
    direct: bool,
) -> Result<(), String> {
    let c = crate::config::read()?;
    let (label, _) = crate::result_windows::enqueue_at(
        json!({"source":"","translated":"","source_code":source,"target_code":target,"engine":c["translator_engine"],"mode":"dynamic","pending":false,"ocr_pending":false,"auto_copy":false}),
    )?;
    let effective = crate::result_windows::payload(&label)?;
    let source = effective["source_code"].as_str().unwrap_or(source);
    let target = effective["target_code"].as_str().unwrap_or(target);
    let (automatic, first) = opening_flags(
        direct,
        crate::result_options::current(&label)["dynamic_auto"] == true,
        crate::capture::initial_frame_needed("dynamic", &c),
    );

    let s = Arc::new(Session {
        region_label: format!("region-{}", crate::id()),
        label,
        stop: AtomicBool::new(false),
        paused: AtomicBool::new(!automatic || frame.width == 0 || frame.height == 0),
        manual_requested: AtomicU8::new(if first { 1 } else { 0 }),
        manual_active: AtomicBool::new(false),
        visible: AtomicBool::new(false),
        ready: AtomicBool::new(false),
        confirmed: AtomicBool::new(frame.width > 0 && frame.height > 0),
        epoch: AtomicU64::new(0),
        interval: AtomicU64::new(c["dynamic_interval"].as_u64().unwrap_or(2000)),
        options: Mutex::new(Options {
            region: Region {
                x: frame.x,
                y: frame.y,
                width: if frame.width > 0 { frame.width } else { 480 },
                height: if frame.height > 0 { frame.height } else { 240 },
            },
            source: source.into(),
            target: target.into(),
            engine: c["translator_engine"].as_str().unwrap_or("hymt").into(),
            last_edit: Instant::now(),
        }),
        phase: Mutex::new("准备识别".into()),
        owner: Mutex::new(
            owner
                .filter(|(_, pid)| *pid != std::process::id())
                .map(|(_, pid)| pid),
        ),
        activity: AtomicU64::new(ACTIVITY.fetch_add(1, Ordering::AcqRel)),
    });
    SESSIONS
        .lock()
        .map_err(|_| "实时翻译状态锁定")?
        .insert(s.label.clone(), s.clone());
    if crate::result_options::current(&s.label)["region_visible"] == true {
        show_region(app, s.clone(), true)?;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        monitor(
            app,
            s,
            if first && !frame.pixels.is_empty() {
                Some(frame)
            } else {
                None
            },
        )
    });
    Ok(())
}
fn monitor(app: tauri::AppHandle, s: Arc<Session>, mut first_frame: Option<crate::capture::Frame>) {
    if !crate::result_windows::wait_for_presentation(&s.label, 0) {
        stop_session(&app, &s.label);
        return;
    }
    let mut last_hash = None;
    let mut last_text = String::new();
    let mut last_epoch = s.epoch.load(Ordering::Acquire);
    let mut due = Instant::now() + Duration::from_millis(s.interval.load(Ordering::Acquire));
    let mut error_backoff = 0u32;
    let mut cached_ocr: Option<(u64, String)> = None;
    while !s.stop.load(Ordering::Acquire) {
        if !crate::result_windows::active(&s.label) {
            break;
        }
        let manual_pending = s.manual_requested.load(Ordering::Acquire) != 0;
        if !s.confirmed.load(Ordering::Acquire)
            || (s.paused.load(Ordering::Acquire) && !manual_pending)
            || crate::capture::selecting()
            || crate::window_geometry::dragging()
            || native_region_dragging(&s)
        {
            std::thread::sleep(Duration::from_millis(80));
            continue;
        }
        let ticket = s.epoch.load(Ordering::Acquire);
        if ticket != last_epoch {
            last_hash = None;
            error_backoff = 0;
            cached_ocr = None;
            last_text.clear();
            last_epoch = ticket;
            due = Instant::now();
        }
        if Instant::now() < due && !manual_pending {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let c = crate::config::read().unwrap_or_default();
        let inactive = c["dynamic_pause_inactive"] == true
            && s.owner
                .lock()
                .ok()
                .and_then(|owner| *owner)
                .is_some_and(|pid| {
                    crate::system::foreground()
                        .is_some_and(|(_, active)| active != pid && active != std::process::id())
                });
        if inactive && !manual_pending {
            phase(&app, &s, "目标应用未激活");
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let (region, source, target, engine, editing) = {
            let o = s.options.lock().unwrap();
            (
                o.region,
                o.source.clone(),
                o.target.clone(),
                o.engine.clone(),
                o.last_edit.elapsed() < Duration::from_millis(250),
            )
        };
        if editing && !manual_pending {
            std::thread::sleep(Duration::from_millis(80));
            continue;
        }
        let request = s.manual_requested.swap(0, Ordering::AcqRel);
        let manual = request != 0;
        let force = request == 2;
        let ticket = s.epoch.load(Ordering::Acquire);
        s.manual_active.store(manual, Ordering::Release);
        let result = (|| {
            let frame = match first_frame.take().filter(|frame| {
                (frame.x, frame.y, frame.width, frame.height)
                    == (region.x, region.y, region.width, region.height)
            }) {
                Some(frame) => frame,
                None => crate::capture_visibility::scene(
                    &app,
                    Some((region.x, region.y, region.width, region.height)),
                    true,
                )?,
            };
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            frame.pixels.hash(&mut hash);
            let hash = hash.finish();
            let result = cycle(
                &s,
                ticket,
                hash,
                &mut last_hash,
                &mut last_text,
                manual,
                || {
                    phase(&app, &s, "正在识别");
                    if let Some((cached, text)) = cached_ocr
                        .as_ref()
                        .filter(|(cached, _)| !force && *cached == hash)
                    {
                        let _ = cached;
                        return Ok(text.clone());
                    }
                    let text = crate::capture::recognize_for(
                        &frame,
                        &crate::result_inputs::ocr_engine_for(&s.label, &c),
                        &source,
                        &target,
                        Some(&s.label),
                    )
                    .map(|v| v["text"].as_str().unwrap_or("").to_owned())?;
                    cached_ocr = Some((hash, text.clone()));
                    Ok(text)
                },
                |text| {
                    phase(&app, &s, "正在翻译");
                    crate::inference::translate_with_session(
                        text,
                        &source,
                        &target,
                        Some(&engine),
                        false,
                        crate::result_options::current(&s.label)["library"].as_str(),
                        force,
                        Some(&s.label),
                    )
                },
                |text, translated| {
                    crate::result_windows::update_at(&s.label, None, cycle_patch(text, translated))
                        .map(|_| ())
                },
            )?;
            phase(
                &app,
                &s,
                if s.paused.load(Ordering::Acquire) && result == "等待下一次检测" {
                    "自动间隔翻译已关闭"
                } else {
                    result
                },
            );
            Ok::<(), String>(())
        })();
        if let Err(error) = result {
            error_backoff = (error_backoff + 1).min(4);
            if current(&s, ticket) {
                let _ = crate::result_windows::update_at(
                    &s.label,
                    None,
                    json!({"error":error,"pending":false}),
                );
                phase(
                    &app,
                    &s,
                    if s.paused.load(Ordering::Acquire) {
                        "本次翻译失败"
                    } else {
                        "本次失败，稍后重试"
                    },
                );
            }
        } else {
            error_backoff = 0;
        }
        s.manual_active.store(false, Ordering::Release);
        let _ = app.emit_to(&s.label, "dynamic-state", state(&s));
        due =
            Instant::now()
                + Duration::from_millis(s.interval.load(Ordering::Acquire).max(
                    if error_backoff > 0 {
                        2000u64 * (1 << error_backoff)
                    } else {
                        0
                    },
                ));
    }
    stop_session(&app, &s.label);
}
#[tauri::command]
pub fn dynamic_state(window: tauri::WebviewWindow) -> Result<Value, String> {
    let s = for_label(window.label())?;
    if window.label() != s.label {
        return Err("无效实时翻译窗口".into());
    }
    Ok(state(&s))
}
#[tauri::command]
pub async fn dynamic_control(
    window: tauri::WebviewWindow,
    action: String,
    value: Option<Value>,
) -> Result<Value, String> {
    let s = for_label(window.label())?;
    if window.label() != s.label {
        return Err("无效实时翻译窗口".into());
    }
    focused(window.label());
    let value = value.unwrap_or(Value::Null);
    if ["refresh", "translate", "resume"].contains(&action.as_str())
        && !s.confirmed.load(Ordering::Acquire)
    {
        show_region(window.app_handle(), s.clone(), true)?;
        phase(window.app_handle(), &s, "调整识别区域后，可点击立即翻译");
        return Ok(state(&s));
    }
    match action.as_str() {
        "refresh" | "translate" => {
            request_manual(window.app_handle(), &s, action == "refresh");
        }
        "pause" => {
            s.paused.store(true, Ordering::Release);
            crate::result_options::patch(&s.label, &json!({"dynamic_auto":false}));
            if !s.manual_active.load(Ordering::Acquire) {
                s.epoch.fetch_add(1, Ordering::AcqRel);
            }
            phase(window.app_handle(), &s, "自动间隔翻译已关闭");
        }
        "resume" => {
            s.paused.store(false, Ordering::Release);
            crate::result_options::patch(&s.label, &json!({"dynamic_auto":true}));
            if !s.manual_active.load(Ordering::Acquire) {
                s.epoch.fetch_add(1, Ordering::AcqRel);
            }
            phase(window.app_handle(), &s, "自动间隔翻译已开启");
        }
        "region" => {
            let show = !s.visible.load(Ordering::Acquire);
            show_region(window.app_handle(), s.clone(), show)?;
        }
        "interval" => {
            let interval = value
                .as_u64()
                .filter(|n| (500..=60000).contains(n))
                .ok_or("检测间隔应为 0.5–60 秒")?;
            s.interval.store(interval, Ordering::Release);
            crate::config::save(json!({"dynamic_interval":interval}))?;
        }
        "engine" => {
            let c = crate::config::read()?;
            let engine = value
                .as_str()
                .filter(|id| crate::api_presets::exists(id, &c))
                .ok_or("翻译引擎无效")?;
            s.options.lock().unwrap().engine = engine.into();
            s.epoch.fetch_add(1, Ordering::AcqRel);
        }
        "library" => {
            crate::result_options::patch(
                &s.label,
                &json!({"library":value.as_str().unwrap_or("__default__")}),
            );
            s.epoch.fetch_add(1, Ordering::AcqRel);
        }
        "languages" => {
            let locked = crate::result_options::current(&s.label);
            let mut value = value.clone();
            if let Some((source, target)) = crate::result_options::locked_direction(&locked) {
                value["source"] = json!(source);
                value["target"] = json!(target);
            }
            let source = value["source"]
                .as_str()
                .filter(|v| *v != "auto" && crate::providers::language_exists(v))
                .ok_or("原文语言无效")?;
            let target = value["target"]
                .as_str()
                .filter(|v| crate::providers::language_exists(v))
                .ok_or("译文语言无效")?;
            if source == target {
                return Err("请选择不同语言".into());
            }
            let mut o = s.options.lock().unwrap();
            o.source = source.into();
            o.target = target.into();
            drop(o);
            s.epoch.fetch_add(1, Ordering::AcqRel);
        }
        _ => return Err("无效实时翻译操作".into()),
    };
    let value = state(&s);
    let _ = window
        .app_handle()
        .emit_to(&s.label, "dynamic-state", &value);
    Ok(value)
}
fn show_region(app: &tauri::AppHandle, s: Arc<Session>, show: bool) -> Result<(), String> {
    s.visible.store(show, Ordering::Release);
    crate::result_options::patch(&s.label, &json!({"region_visible":show}));
    let app = app.clone();
    app.clone()
        .run_on_main_thread(move || {
            if let Some(w) = app.get_webview_window(&s.region_label) {
                let _ = if show { w.show() } else { w.hide() };
                if show {
                    s.confirmed.store(true, Ordering::Release);
                    if let Some(result) = app.get_webview_window(&s.label) {
                        let _ = result.set_focus();
                    }
                }
                return;
            }
            if !show {
                return;
            }
            let region = s.options.lock().unwrap().region;
            let result = WebviewWindowBuilder::new(
                &app,
                &s.region_label,
                WebviewUrl::App("region.html".into()),
            )
            .title(crate::localization::text("研译 · 实时识别区域"))
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(true)
            .min_inner_size(32.0, 32.0)
            .visible(false)
            .data_directory(crate::root().unwrap().join("webview-data"))
            .build();
            match result {
                Ok(w) => {
                    let pad = (8.0 * w.scale_factor().unwrap_or(1.0)).round() as i32;
                    let _ = w
                        .set_position(tauri::PhysicalPosition::new(region.x - pad, region.y - pad));
                    let _ = w.set_size(tauri::PhysicalSize::new(
                        region.width + 2 * pad as u32,
                        region.height + 2 * pad as u32,
                    ));
                    s.ready.store(true, Ordering::Release);
                    s.confirmed.store(true, Ordering::Release);
                    let _ = w.show();
                    if let Some(result) = app.get_webview_window(&s.label) {
                        let _ = result.set_focus();
                    }
                }
                Err(e) => {
                    s.visible.store(false, Ordering::Release);
                    phase(&app, &s, &format!("无法打开选区：{e}"));
                }
            }
        })
        .map_err(|e| e.to_string())
}
pub fn region_geometry(window: &tauri::Window) {
    let Ok(s) = for_label(window.label()) else {
        return;
    };
    if window.label() != s.region_label || !s.ready.load(Ordering::Acquire) {
        return;
    }
    let (Ok(p), Ok(z)) = (window.outer_position(), window.inner_size()) else {
        return;
    };
    let pad = (8.0 * window.scale_factor().unwrap_or(1.0)).round() as i32;
    if z.width <= 2 * pad as u32 + 7 || z.height <= 2 * pad as u32 + 7 {
        return;
    }
    let region = Region {
        x: p.x + pad,
        y: p.y + pad,
        width: z.width - 2 * pad as u32,
        height: z.height - 2 * pad as u32,
    };
    let mut o = s.options.lock().unwrap();
    if o.region == region {
        return;
    }
    o.region = region;
    o.last_edit = Instant::now();
    s.epoch.fetch_add(1, Ordering::AcqRel);
    drop(o);
    schedule_region_notice(window.app_handle(), s);
}
// Geometry is recorded immediately, but the result toolbar does not need a full
// state/DOM update for every pixel moved by the native drag loop.
static REGION_NOTICES: std::sync::LazyLock<Mutex<std::collections::HashSet<String>>> =
    std::sync::LazyLock::new(|| Mutex::new(std::collections::HashSet::new()));
static NATIVE_REGION_DRAGS: std::sync::LazyLock<Mutex<std::collections::HashSet<String>>> =
    std::sync::LazyLock::new(|| Mutex::new(std::collections::HashSet::new()));
fn native_region_dragging(session: &Session) -> bool {
    let mut drags = NATIVE_REGION_DRAGS.lock().unwrap();
    if !drags.contains(&session.region_label) {
        return false;
    }
    #[cfg(windows)]
    if unsafe {
        windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(
            windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON.0 as i32,
        )
    } < 0
    {
        return true;
    }
    drags.remove(&session.region_label);
    drop(drags);
    // Keep the normal settling delay after release, including when the pointer
    // was held stationary: do not OCR a selection still being edited.
    session.options.lock().unwrap().last_edit = Instant::now();
    false
}
fn schedule_region_notice(app: &tauri::AppHandle, session: Arc<Session>) {
    if !REGION_NOTICES
        .lock()
        .unwrap()
        .insert(session.region_label.clone())
    {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        // Clear before sampling so an update racing this final sample schedules
        // its own trailing notification instead of getting lost.
        REGION_NOTICES.lock().unwrap().remove(&session.region_label);
        if !session.stop.load(Ordering::Acquire) && session.ready.load(Ordering::Acquire) {
            let _ = app.emit_to(&session.label, "dynamic-state", state(&session));
        }
    });
}
#[tauri::command]
pub async fn dynamic_region_action(
    window: tauri::WebviewWindow,
    edge: String,
    gesture: Option<String>,
) -> Result<Value, String> {
    let s = for_label(window.label())?;
    if window.label() != s.region_label {
        return Err("无效区域窗口".into());
    }
    if edge != "move" && !["n", "s", "w", "e", "nw", "ne", "sw", "se"].contains(&edge.as_str()) {
        return Err("无效边框".into());
    }
    if gesture.as_ref().is_some_and(|v| v.len() > 64) {
        return Err("无效交互标记".into());
    }
    NATIVE_REGION_DRAGS
        .lock()
        .unwrap()
        .insert(s.region_label.clone());
    s.epoch.fetch_add(1, Ordering::AcqRel);
    let result = if edge == "move" {
        window.start_dragging().map_err(|e| e.to_string())
    } else {
        let direction = match edge.as_str() {
            "n" => "North",
            "s" => "South",
            "w" => "West",
            "e" => "East",
            "nw" => "NorthWest",
            "ne" => "NorthEast",
            "sw" => "SouthWest",
            "se" => "SouthEast",
            _ => return Err("无效边框".into()),
        };
        let webview: &tauri::Webview = window.as_ref();
        webview
            .window()
            .start_resize_dragging(
                serde_json::from_value(json!(direction)).map_err(|_| "无法识别调整方向")?,
            )
            .map_err(|e| e.to_string())
    };
    if result.is_err() {
        NATIVE_REGION_DRAGS.lock().unwrap().remove(&s.region_label);
    }
    result?;
    #[cfg(windows)]
    if let Some(gesture) = gesture {
        let app = window.app_handle().clone();
        let label = s.region_label.clone();
        std::thread::spawn(move || {
            let start = Instant::now();
            while !s.stop.load(Ordering::Acquire)
                && start.elapsed() < Duration::from_secs(600)
                && unsafe {
                    windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(
                        windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON.0 as i32,
                    )
                } < 0
            {
                std::thread::sleep(Duration::from_millis(32));
            }
            let _ = app.emit_to(&label, "region-drag-ended", json!({"gesture":gesture}));
        });
        return Ok(json!({"tracking":true}));
    }
    Ok(json!({"tracking":false}))
}
pub fn position_result(w: &tauri::WebviewWindow) {
    let Ok(s) = for_label(w.label()) else { return };
    if w.label() != s.label {
        return;
    }
    let r = s.options.lock().unwrap().region;
    let Ok(size) = w.outer_size() else { return };
    let Ok(Some(m)) = w.current_monitor() else {
        return;
    };
    let p = m.position();
    let z = m.size();
    let right = r.x + r.width as i32 + 16;
    let left = r.x - size.width as i32 - 16;
    let (x, y) = if right + size.width as i32 <= p.x + z.width as i32 {
        (right, r.y)
    } else if left >= p.x {
        (left, r.y)
    } else if r.y + r.height as i32 + 16 + size.height as i32 <= p.y + z.height as i32 {
        (r.x, r.y + r.height as i32 + 16)
    } else {
        (r.x, r.y - size.height as i32 - 16)
    };
    let _ = w.set_position(tauri::PhysicalPosition::new(
        x.clamp(p.x, (p.x + z.width as i32 - size.width as i32).max(p.x)),
        y.clamp(p.y, (p.y + z.height as i32 - size.height as i32).max(p.y)),
    ));
}

// None marks an intermediate OCR result: omit the translation so the current
// readable result stays on screen until the replacement is complete.
fn cycle_patch(source: &str, translated: Option<&str>) -> Value {
    let mut value =
        json!({"source":source,"pending":translated.is_none(),"ocr_pending":false,"error":null});
    if let Some(translated) = translated {
        value["translated"] = json!(translated);
    }
    value
}
fn cycle(
    s: &Session,
    ticket: u64,
    hash: u64,
    last_hash: &mut Option<u64>,
    last_text: &mut String,
    force: bool,
    ocr: impl FnOnce() -> Result<String, String>,
    translate: impl FnOnce(&str) -> Result<String, String>,
    mut publish: impl FnMut(&str, Option<&str>) -> Result<(), String>,
) -> Result<&'static str, String> {
    if !current(s, ticket) {
        return Ok("任务已更新");
    }
    if !force && *last_hash == Some(hash) {
        return Ok("等待画面变化");
    }
    let text = ocr()?.trim().to_owned();
    if !current(s, ticket) {
        return Ok("任务已更新");
    }
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        publish("", Some(""))?;
        *last_hash = Some(hash);
        last_text.clear();
        return Ok("未识别到文字");
    }
    if !force && normalized == *last_text {
        *last_hash = Some(hash);
        return Ok("文字未变化");
    }
    publish(&text, None)?;
    let translated = translate(&text)?;
    if !current(s, ticket) {
        return Ok("任务已更新");
    }
    publish(&text, Some(&translated))?;
    *last_hash = Some(hash);
    *last_text = normalized;
    Ok("等待下一次检测")
}
#[cfg(test)]
mod tests {
    #[test]
    fn pending_cycle_does_not_clear_the_previous_translation() {
        let pending = super::cycle_patch("new source", None);
        assert_eq!(pending["pending"], true);
        assert!(pending.get("translated").is_none());
        let complete = super::cycle_patch("new source", Some("new translation"));
        assert_eq!(complete["pending"], false);
        assert_eq!(complete["translated"], "new translation");
        assert_eq!(super::cycle_patch("", Some(""))["translated"], "");
    }
    #[test]
    fn multiple_regions_route_by_window_and_global_scope_uses_last_interaction() {
        use super::*;
        let mut a = fixture();
        a.label = "live-registry-a".into();
        a.region_label = "live-region-a".into();
        let mut b = fixture();
        b.label = "live-registry-b".into();
        b.region_label = "live-region-b".into();
        let a = Arc::new(a);
        let b = Arc::new(b);
        {
            let mut map = SESSIONS.lock().unwrap();
            map.insert(a.label.clone(), a.clone());
            map.insert(b.label.clone(), b.clone());
        }
        focused(&b.label);
        focused(&a.region_label);
        assert_eq!(scoped_sessions(false)[0].label, a.label);
        assert_eq!(scoped_sessions(true).len(), 2);
        assert_eq!(for_label(&b.region_label).unwrap().label, b.label);
        a.paused.store(true, Ordering::Release);
        a.options.lock().unwrap().region.x = 500;
        assert!(!b.paused.load(Ordering::Acquire));
        assert_eq!(b.options.lock().unwrap().region.x, 0);
        // A closed session is excluded without disturbing another area's state.
        a.stop.store(true, Ordering::Release);
        assert_eq!(scoped_sessions(false)[0].label, b.label);
        let mut map = SESSIONS.lock().unwrap();
        map.remove(&a.label);
        map.remove(&b.label);
    }
    #[test]
    fn direct_open_restores_automatic_option_but_never_forces_an_initial_capture() {
        for a in [false, true] {
            for first in [false, true] {
                assert_eq!(super::opening_flags(true, a, first), (a, false));
                assert_eq!(super::opening_flags(false, a, first), (a, first));
            }
        }
    }
    use super::*;
    #[test]
    fn manual_refresh_runs_while_paused_and_forces_unchanged_content() {
        let s = fixture();
        s.paused.store(true, Ordering::Release);
        assert!(!current(&s, 0));
        s.manual_active.store(true, Ordering::Release);
        let mut hash = Some(7);
        let mut text = "same".to_string();
        let mut published = Vec::new();
        let translated = std::cell::Cell::new(false);
        cycle(
            &s,
            0,
            7,
            &mut hash,
            &mut text,
            true,
            || Ok("same".into()),
            |_| {
                translated.set(true);
                Ok("译文".into())
            },
            |a, b| {
                published.push((a.to_string(), b.map(str::to_owned)));
                Ok(())
            },
        )
        .unwrap();
        assert!(translated.get());
        assert_eq!(published.first().unwrap().1, None);
        assert_eq!(published.last().unwrap().1.as_deref(), Some("译文"));
        assert!(s.paused.load(Ordering::Acquire));
        s.manual_active.store(false, Ordering::Release);
        assert!(!current(&s, 0));
    }
    #[test]
    fn pending_manual_request_invalidates_an_automatic_cycle() {
        let s = fixture();
        s.manual_requested.store(2, Ordering::Release);
        assert!(!current(&s, 0));
    }
    fn fixture() -> Session {
        Session {
            label: "fixture".into(),
            region_label: "region-fixture".into(),
            stop: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            manual_requested: AtomicU8::new(0),
            manual_active: AtomicBool::new(false),
            visible: AtomicBool::new(false),
            ready: AtomicBool::new(false),
            confirmed: AtomicBool::new(true),
            epoch: AtomicU64::new(0),
            interval: AtomicU64::new(1000),
            options: Mutex::new(Options {
                region: Region {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
                source: "en".into(),
                target: "zh".into(),
                engine: "argos".into(),
                last_edit: Instant::now(),
            }),
            phase: Mutex::new(String::new()),
            owner: Mutex::new(None),
            activity: AtomicU64::new(0),
        }
    }
    #[test]
    fn unchanged_images_and_text_do_not_retranslate() {
        let s = fixture();
        let mut hash = None;
        let mut text = String::new();
        let mut output = Vec::new();
        cycle(
            &s,
            0,
            1,
            &mut hash,
            &mut text,
            false,
            || Ok("one\ntwo".into()),
            |_| Ok("译文".into()),
            |a, b| {
                output.push((a.to_owned(), b.map(str::to_owned)));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(output.len(), 2);
        assert_eq!(
            cycle(
                &s,
                0,
                1,
                &mut hash,
                &mut text,
                false,
                || panic!("unchanged image must skip OCR"),
                |_| panic!(),
                |_, _| panic!()
            )
            .unwrap(),
            "等待画面变化"
        );
        assert_eq!(
            cycle(
                &s,
                0,
                2,
                &mut hash,
                &mut text,
                false,
                || Ok("one two".into()),
                |_| panic!("unchanged text must skip translation"),
                |_, _| panic!()
            )
            .unwrap(),
            "文字未变化"
        );
    }
    #[test]
    fn pause_and_new_region_discard_late_translation() {
        let s = fixture();
        let mut hash = None;
        let mut text = String::new();
        let mut output = Vec::new();
        cycle(
            &s,
            0,
            1,
            &mut hash,
            &mut text,
            false,
            || Ok("source".into()),
            |_| {
                s.epoch.fetch_add(1, Ordering::AcqRel);
                Ok("late".into())
            },
            |a, b| {
                output.push((a.to_owned(), b.map(str::to_owned)));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(output, vec![("source".into(), None)]);
        assert_eq!(hash, None);
        s.paused.store(true, Ordering::Release);
        assert!(!current(&s, 1));
        s.paused.store(false, Ordering::Release);
        cycle(
            &s,
            1,
            2,
            &mut hash,
            &mut text,
            false,
            || Ok(String::new()),
            |_| panic!(),
            |a, b| {
                assert!(a.is_empty() && b == Some(""));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(hash, Some(2));
    }
}
