use serde_json::{json, Value};
pub fn defaults() -> Value {
    serde_json::from_str(include_str!("../../web/toolbar-defaults.json")).unwrap()
}
pub fn preview_widths(value: &Value) -> Value {
    let mut out = json!({});
    for mode in ["translation", "ocr_only", "dynamic"] {
        out[mode] = json!(value[mode].as_u64().unwrap_or(640).clamp(460, 1600));
    }
    out
}
fn bounds(id: &str) -> (u64, u64) {
    match id {
        "engine" | "ocr_engine" | "library" => (80, 240),
        "interval" => (88, 180),
        "font" => (60, 120),
        "drag" => (12, 28),
        "close" => (24, 40),
        _ => (24, 56),
    }
}
pub fn clean(value: &Value) -> Result<Value, String> {
    if !value.is_object() {
        return Err("小窗工具栏配置无效".into());
    }
    let default = defaults();
    let mut out = json!({});
    for mode in ["translation", "ocr_only", "dynamic"] {
        let original = default[mode].as_array().unwrap();
        let mut rows = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for row in value[mode]
            .as_array()
            .into_iter()
            .flatten()
            .chain(original.iter())
        {
            let id = row["id"].as_str().unwrap_or("");
            let Some(base) = original.iter().find(|x| x["id"] == id) else {
                continue;
            };
            if !seen.insert(id.to_owned()) {
                continue;
            }
            let (lo, hi) = bounds(id);
            rows.push(json!({"id":id,"visible":id=="close"||row["visible"].as_bool().unwrap_or(base["visible"].as_bool().unwrap()),"width":row["width"].as_u64().unwrap_or(base["width"].as_u64().unwrap()).clamp(lo,hi),"align":if id=="close"||row["align"]=="right"{"right"}else{"left"},"background":crate::popup_style::background(&row["background"]),"opacity":crate::popup_style::opacity(&row["opacity"]),"border":crate::popup_style::border(&row["border"]),"border_opacity":crate::popup_style::opacity(&row["border_opacity"])}));
        }
        if mode == "ocr_only"
            && !value[mode]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["id"] == "library"))
        {
            if let Some(index) = rows.iter().position(|r| r["id"] == "library") {
                let library = rows.remove(index);
                let after = rows
                    .iter()
                    .position(|r| r["id"] == "engine")
                    .map(|i| i + 1)
                    .unwrap_or(0);
                rows.insert(after, library);
            }
        }
        for (new_id, after) in [("ocr_engine", "engine"), ("refresh", "translate")] {
            if !value[mode]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["id"] == new_id))
            {
                let index = rows.iter().position(|r| r["id"] == new_id).unwrap();
                let row = rows.remove(index);
                let at = rows
                    .iter()
                    .position(|r| r["id"] == after)
                    .map(|i| i + 1)
                    .unwrap_or(0);
                rows.insert(at, row);
            }
        }
        for new_id in ["immersive", "settings"] {
            if !value[mode]
                .as_array()
                .is_some_and(|v| v.iter().any(|r| r["id"] == new_id))
            {
                let at = rows.iter().position(|r| r["id"] == new_id).unwrap();
                let row = rows.remove(at);
                let at = rows
                    .iter()
                    .position(|r| r["id"] == "source" || r["id"] == "pin")
                    .unwrap_or(rows.len());
                rows.insert(at, row);
            }
        }
        rows.sort_by_key(|r| r["id"] == "close");
        out[mode] = json!(rows);
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_widths_are_independent_and_bounded() {
        let widths = preview_widths(&json!({"translation":900,"ocr_only":500,"dynamic":1200}));
        assert_eq!(
            widths,
            json!({"translation":900,"ocr_only":500,"dynamic":1200})
        );
        assert_eq!(
            preview_widths(&json!({"translation":1,"dynamic":99999})),
            json!({"translation":460,"ocr_only":640,"dynamic":1600})
        );
    }
    #[test]
    fn close_cannot_be_hidden_and_widths_and_ids_are_bounded() {
        let v=clean(&json!({"translation":[{"id":"close","visible":false,"align":"left","width":0},{"id":"engine","visible":true,"width":999},{"id":"secret","visible":true}]})).unwrap();
        let a = v["translation"].as_array().unwrap();
        assert_eq!(a.last().unwrap()["id"], "close");
        assert_eq!(a.last().unwrap()["visible"], true);
        assert_eq!(a.last().unwrap()["align"], "right");
        assert_eq!(
            a.iter().find(|r| r["id"] == "engine").unwrap()["width"],
            240
        );
        assert!(!a.iter().any(|r| r["id"] == "secret"));
        assert_eq!(v["ocr_only"], defaults()["ocr_only"]);
        let colors =
            clean(&json!({"translation":[{"id":"engine","border":"#118833","border_opacity":20}]}))
                .unwrap();
        let row = &colors["translation"][0];
        assert_eq!(row["border"], "#118833");
        assert_eq!(row["border_opacity"], 20);
    }
}
