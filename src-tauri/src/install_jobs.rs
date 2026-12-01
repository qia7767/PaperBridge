//! One background installation, shared by all windows. Control never takes INSTALL.
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::{LazyLock, Mutex},
};
use tauri::Emitter;
static JOB: LazyLock<Mutex<Value>> = LazyLock::new(|| Mutex::new(json!({"active":false})));
thread_local! { static CONTROL: RefCell<Option<PathBuf>> = const { RefCell::new(None) }; }
thread_local! { static DOWNLOAD_THREADS: RefCell<Option<u64>> = const { RefCell::new(None) }; }
pub fn thread_count() -> Option<u64> {
    DOWNLOAD_THREADS.with(|value| *value.borrow())
}
fn emit(state: &Value) {
    if let Some(app) = crate::system::APP.get() {
        let _ = app.emit("install-job-state", state);
    }
}
fn write_control(path: &std::path::Path, action: &str) -> Result<(), String> {
    std::fs::create_dir_all(path.parent().ok_or("控制路径无效")?).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("{}.tmp", crate::id()));
    std::fs::write(&tmp, serde_json::to_vec(&json!({"action":action})).unwrap())
        .map_err(|e| e.to_string())?;
    let mut failure = None;
    for _ in 0..40 {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                failure = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }
    let _ = std::fs::remove_file(tmp);
    Err(failure.unwrap().to_string())
}
pub fn control_path() -> Option<PathBuf> {
    CONTROL.with(|c| c.borrow().clone())
}
pub fn run<T>(label: &str, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    run_named(label, label, work)
}
pub fn run_named<T>(
    label: &str,
    target: &str,
    work: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let id = crate::id();
    let configured_threads = crate::config::read()?
        .get("download_threads")
        .and_then(Value::as_u64)
        .unwrap_or(4)
        .clamp(1, 8);
    let path = crate::root()?
        .join("data/install-control")
        .join(format!("{id}.json"));
    {
        let mut state = JOB.lock().map_err(|_| "安装任务状态锁定")?;
        if state["active"] == true {
            return Err("另一个安装任务正在运行".into());
        }
        write_control(&path, "run")?;
        *state = json!({"id":id,"active":true,"status":"running","label":label,"target":target,"configured_threads":configured_threads,"pausable":true,"cancellable":true,"progress":{"message":"准备安装…"}});
        emit(&state);
    }
    CONTROL.with(|c| *c.borrow_mut() = Some(path.clone()));
    DOWNLOAD_THREADS.with(|value| *value.borrow_mut() = Some(configured_threads));
    let result = work();
    DOWNLOAD_THREADS.with(|value| *value.borrow_mut() = None);
    CONTROL.with(|c| *c.borrow_mut() = None);
    if let Ok(mut state) = JOB.lock() {
        state["active"] = json!(false);
        state["status"] = json!(if result.is_ok() {
            "completed"
        } else if result
            .as_ref()
            .err()
            .is_some_and(|e| e.starts_with("安装已取消"))
        {
            "cancelled"
        } else {
            "failed"
        });
        state["message"] = json!(result
            .as_ref()
            .err()
            .map(String::as_str)
            .unwrap_or("安装完成"));
        emit(&state);
    }
    let _ = std::fs::remove_file(path);
    result
}
pub fn progress(path: &str, update: &Value) {
    let Some(name) = std::path::Path::new(path)
        .file_stem()
        .and_then(|n| n.to_str())
    else {
        return;
    };
    if let Ok(mut state) = JOB.lock() {
        if state["id"] != name || state["active"] != true {
            return;
        }
        if let Some(fields) = update.as_object() {
            for (k, v) in fields {
                state["progress"][k] = v.clone();
            }
        }
        for key in ["pausable", "cancellable"] {
            if update[key].is_boolean() {
                state[key] = update[key].clone();
            }
        }
        if let Some(status) = update["control_state"].as_str() {
            state["status"] = json!(status);
        }
        emit(&state);
    }
}
#[tauri::command]
pub async fn install_job_state() -> Value {
    tauri::async_runtime::spawn_blocking(snapshot)
        .await
        .unwrap_or(json!({"active":false}))
}
pub fn snapshot() -> Value {
    JOB.lock()
        .map(|v| v.clone())
        .unwrap_or(json!({"active":false}))
}
fn transition(state: &mut Value, id: &str, action: &str) -> Result<&'static str, String> {
    if state["active"] != true || state["id"] != id {
        return Err("该安装任务已结束，请刷新状态".into());
    }
    let (command, status) = match action {
        "pause" if state["pausable"] != false => ("pause", "pausing"),
        "resume" => ("run", "running"),
        "cancel" if state["cancellable"] != false => ("cancel", "cancelling"),
        "pause" | "cancel" => return Err("正在启用文件，请等待当前步骤完成".into()),
        _ => return Err("无效安装控制操作".into()),
    };
    state["status"] = json!(status);
    Ok(command)
}
#[tauri::command]
pub async fn install_job_control(id: String, action: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || control(&id, &action))
        .await
        .map_err(|e| e.to_string())?
}
fn control(id: &str, action: &str) -> Result<Value, String> {
    let mut state = JOB.lock().map_err(|_| "安装任务状态锁定")?;
    let mut next = state.clone();
    let command = transition(&mut next, id, action)?;
    // The id comes from the active state and cannot be used to choose arbitrary files.
    let path = crate::root()?
        .join("data/install-control")
        .join(format!("{id}.json"));
    write_control(&path, command)?;
    *state = next;
    emit(&state);
    Ok(state.clone())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_stale_controls_and_protects_file_activation() {
        let mut state = json!({"active":true,"id":"new-job","pausable":true,"cancellable":true});
        assert!(transition(&mut state, "old-job", "cancel").is_err());
        assert_eq!(transition(&mut state, "new-job", "pause").unwrap(), "pause");
        assert_eq!(transition(&mut state, "new-job", "resume").unwrap(), "run");
        state["pausable"] = json!(false);
        state["cancellable"] = json!(false);
        assert!(transition(&mut state, "new-job", "cancel").is_err());
        assert!(transition(&mut state, "new-job", "pause").is_err());
    }
}
