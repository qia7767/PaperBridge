//! Sparse, in-memory settings edits shared by the settings webviews for this process.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};
use tauri::Emitter;

#[derive(Clone, Deserialize, Serialize)]
struct Change {
    path: Vec<String>,
    before: Value,
    after: Value,
}
#[derive(Clone, Deserialize, Serialize)]
struct Step {
    changes: Vec<Change>,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    target: Value,
    #[serde(default)]
    group: String,
}
#[derive(Default)]
struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    revision: u64,
}
static HISTORIES: LazyLock<Mutex<HashMap<String, History>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

impl History {
    fn state(&self, scope: &str) -> Value {
        json!({"scope":scope,"undo":self.undo.len(),"redo":self.redo.len(),"revision":self.revision})
    }
    fn record(&mut self, mut step: Step) {
        step.changes.retain(|c| c.before != c.after);
        if step.changes.is_empty() {
            return;
        }
        if self.redo.is_empty()
            && !step.group.is_empty()
            && self
                .undo
                .last()
                .is_some_and(|s| s.group == step.group && s.kind == step.kind)
        {
            let last = self.undo.last_mut().unwrap();
            for change in step.changes {
                if let Some(old) = last.changes.iter_mut().find(|c| c.path == change.path) {
                    old.after = change.after;
                } else {
                    last.changes.push(change);
                }
            }
            last.changes.retain(|c| c.before != c.after);
            if last.changes.is_empty() {
                self.undo.pop();
            }
        } else {
            self.undo.push(step);
        }
        self.redo.clear();
        self.revision += 1;
    }
    fn restore(&mut self, redo: bool, scope: &str) -> Option<Value> {
        let step = if redo {
            self.redo.pop()?
        } else {
            self.undo.pop()?
        };
        self.revision += 1;
        let changes: Vec<Value> = step
            .changes
            .iter()
            .map(|c| json!({"path":c.path,"value":if redo {&c.after}else{&c.before}}))
            .collect();
        let mut result = self.state(scope);
        result["changes"] = json!(changes);
        result["kind"] = json!(step.kind);
        result["target"] = step.target.clone();
        if redo {
            self.undo.push(step);
        } else {
            self.redo.push(step);
        }
        result["undo"] = json!(self.undo.len());
        result["redo"] = json!(self.redo.len());
        Some(result)
    }
}

#[tauri::command]
pub async fn settings_history_action(
    app: tauri::AppHandle,
    action: String,
    scope: String,
    step: Option<Value>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if ![
            "windows",
            "general",
            "providers",
            "tools",
            "shortcuts",
            "dynamic",
        ]
        .contains(&scope.as_str())
        {
            return Err("设置页面无效".into());
        }
        let mut histories = HISTORIES.lock().map_err(|_| "设置操作记录暂时不可用")?;
        let history = histories.entry(scope.clone()).or_default();
        let result = match action.as_str() {
            "record" => {
                let value = step.ok_or("缺少设置操作")?;
                if value.to_string().len() > 524288 {
                    return Err("设置操作过大".into());
                }
                let step: Step = serde_json::from_value(value).map_err(|_| "设置操作无效")?;
                if step.changes.len() > 256
                    || step.changes.iter().any(|c| {
                        c.path.is_empty()
                            || c.path.len() > 12
                            || c.path.iter().any(|s| {
                                s.len() > 100
                                    || ["__proto__", "constructor", "prototype"]
                                        .contains(&s.as_str())
                            })
                    })
                {
                    return Err("设置操作无效".into());
                }
                history.record(step);
                history.state(&scope)
            }
            "undo" | "redo" => history
                .restore(action == "redo", &scope)
                .unwrap_or_else(|| history.state(&scope)),
            "state" => history.state(&scope),
            _ => return Err("设置操作无效".into()),
        };
        drop(histories);
        let _ = app.emit("settings-history-changed", &result);
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    fn step(before: Value, after: Value, group: &str) -> Step {
        Step {
            changes: vec![Change {
                path: vec!["source".into(), "color".into()],
                before,
                after,
            }],
            kind: "translation".into(),
            target: json!({"style":"source.color"}),
            group: group.into(),
        }
    }
    #[test]
    fn color_picker_gestures_merge_and_redo_is_invalidated_by_a_new_edit() {
        let mut h = History::default();
        h.record(step(json!("#111111"), json!("#222222"), "one-gesture"));
        h.record(step(json!("#222222"), json!("#333333"), "one-gesture"));
        assert_eq!(h.undo.len(), 1);
        assert_eq!(
            h.restore(false, "windows").unwrap()["changes"][0]["value"],
            "#111111"
        );
        assert_eq!(
            h.restore(true, "windows").unwrap()["changes"][0]["value"],
            "#333333"
        );
        h.restore(false, "windows");
        h.record(step(json!("#111111"), json!("#444444"), "another-gesture"));
        assert!(h.redo.is_empty());
        assert!(h.restore(true, "windows").is_none());
    }
    #[test]
    fn returning_to_the_start_of_a_gesture_does_not_leave_a_noop_step() {
        let mut h = History::default();
        h.record(step(json!(10), json!(20), "one"));
        h.record(step(json!(20), json!(10), "one"));
        assert!(h.undo.is_empty());
    }
}
