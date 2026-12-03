//! Bounded, local timing summaries for selection motion; background writes only.
use serde_json::{json, Value};
use std::sync::{LazyLock, Mutex};
static SAMPLES: LazyLock<Mutex<Vec<Value>>> = LazyLock::new(|| Mutex::new(Vec::new()));
fn clean(sample: &Value) -> Result<Value, String> {
    let kind = sample["kind"]
        .as_str()
        .filter(|v| {
            [
                "capture-draw",
                "capture-move",
                "capture-resize",
                "region-move",
                "region-resize",
            ]
            .contains(v)
        })
        .ok_or("无效交互类型")?;
    let number = |key: &str, max: f64| {
        sample[key]
            .as_f64()
            .filter(|v| v.is_finite() && *v >= 0. && *v <= max)
            .ok_or("无效交互时长")
    };
    let mut value = json!({"kind":kind,"duration_ms":number("duration_ms",3600000.)?,"frames":number("frames",10000000.)?,"moves":number("moves",10000000.)?,"max_frame_gap_ms":number("max_frame_gap_ms",3600000.)?});
    value["resume_to_paint_ms"] = Value::Array(
        sample["resume_to_paint_ms"]
            .as_array()
            .ok_or("无效帧记录")?
            .iter()
            .take(8)
            .filter_map(|v| {
                v.as_f64()
                    .filter(|v| v.is_finite() && *v >= 0. && *v <= 60000.)
                    .map(|v| json!(v))
            })
            .collect(),
    );
    Ok(value)
}
#[tauri::command]
pub async fn interaction_timing(window: tauri::WebviewWindow, sample: Value) -> Result<(), String> {
    if !(window.label().starts_with("capture-") || window.label().starts_with("region-")) {
        return Err("无效交互窗口".into());
    }
    let mut sample = clean(&sample)?;
    tauri::async_runtime::spawn_blocking(move || {
        sample["recorded_at"] = json!(chrono::Utc::now().to_rfc3339());
        let mut values = SAMPLES.lock().map_err(|_| "交互记录正在使用中")?;
        values.push(sample);
        if values.len() > 16 {
            values.remove(0);
        }
        crate::config::atomic(
            &crate::root()?.join("data/interaction-timing.json"),
            &json!({"version":1,"samples":*values}),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    #[test]
    fn timing_records_are_numeric_and_bounded() {
        let input = serde_json::json!({"kind":"capture-move","duration_ms":300.,"frames":18,"moves":4,"max_frame_gap_ms":17.,"resume_to_paint_ms":[9.,12.],"text":"must not be persisted"});
        let output = super::clean(&input).unwrap();
        assert!(output.get("text").is_none());
        assert_eq!(output["resume_to_paint_ms"], input["resume_to_paint_ms"]);
        let mut invalid = input.clone();
        invalid["duration_ms"] = serde_json::json!(-1);
        assert!(super::clean(&invalid).is_err());
        invalid = input;
        invalid["kind"] = serde_json::json!("other");
        assert!(super::clean(&invalid).is_err());
    }
}
