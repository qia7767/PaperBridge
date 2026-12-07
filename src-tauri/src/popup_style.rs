use serde_json::{json, Value};
#[path = "font_families.rs"]
mod fonts;
#[path = "style_presets.rs"]
mod presets;
pub fn defaults() -> Value {
    clean(&Value::Null)
}
fn color(v: &Value, fallback: &str) -> String {
    v.as_str()
        .filter(|s| {
            s.len() == 7
                && s.starts_with('#')
                && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        })
        .unwrap_or(fallback)
        .to_owned()
}
pub fn background(v: &Value) -> Value {
    if v.is_null() {
        Value::Null
    } else {
        json!(color(v, "#f8fafc"))
    }
}
pub fn border(v: &Value) -> Value {
    if v.is_null() {
        Value::Null
    } else {
        json!(color(v, "#dce5ef"))
    }
}
pub fn opacity(v: &Value) -> u64 {
    v.as_f64().unwrap_or(100.0).clamp(0.0, 100.0).round() as u64
}
pub fn clean(value: &Value) -> Value {
    let mut out = json!({});
    for mode in ["translation", "ocr_only", "dynamic"] {
        let v = &value[mode];
        let mut style = json!({"preset_priority":v["preset_priority"]==true,"immersive_default":v["immersive_default"]==true,"immersive_scrollbars":v["immersive_scrollbars"]==true,"background":color(&v["background"],"#ffffff"),"background_opacity":opacity(&v["background_opacity"]),"border":color(&v["border"],"#dce5ef"),"border_opacity":opacity(&v["border_opacity"])});
        style["window_shadow"] = json!(v["window_shadow"] != false);
        style["sentence_highlight_enabled"] = json!(v["sentence_highlight_enabled"] != false);
        style["sentence_highlight_color"] = json!(color(&v["sentence_highlight_color"], "#60a5fa"));
        style["scrollbar_color"] = json!(color(&v["scrollbar_color"], "#8a98a9"));
        style["scrollbar_opacity"] = json!(opacity(&v["scrollbar_opacity"]));
        style["scrollbar_track"] = json!(color(&v["scrollbar_track"], "#ffffff"));
        style["scrollbar_track_opacity"] = json!(if v["scrollbar_track_opacity"].is_null() {
            0
        } else {
            opacity(&v["scrollbar_track_opacity"])
        });
        style["scrollbar_width"] = json!(v["scrollbar_width"].as_u64().unwrap_or(8).clamp(4, 20));
        style["scrollbar_radius"] = json!(v["scrollbar_radius"].as_u64().unwrap_or(4).min(10));
        for side in ["source", "target"] {
            let s = &v[side];
            let font = s["font"]
                .as_str()
                .unwrap_or("")
                .chars()
                .filter(|c| !c.is_control())
                .take(80)
                .collect::<String>();
            style[side] = json!({"background":color(&s["background"],if side=="source"{"#ffffff"}else{"#f8fafc"}),"background_opacity":opacity(&s["background_opacity"]),"border":color(&s["border"],"#dce5ef"),"border_opacity":opacity(&s["border_opacity"]),"color":color(&s["color"],"#243650"),"opacity":opacity(&s["opacity"]),"font":font,"size":s["size"].as_u64().unwrap_or(14).clamp(10,200)});
        }
        out[mode] = style;
    }
    out
}
/// Old versions used one global preference. Preserve it until each style has
/// its own explicit value; subsequent main-window changes cannot override it.
pub fn from_settings(settings: &Value) -> Value {
    let mut styles = settings["result_styles"].clone();
    if !styles.is_object() {
        styles = json!({});
    }
    for kind in ["translation", "ocr_only", "dynamic"] {
        if !styles[kind].is_object() {
            styles[kind] = json!({});
        }
        if styles[kind]["sentence_highlight_enabled"].is_null() {
            styles[kind]["sentence_highlight_enabled"] =
                json!(settings["sentence_highlight_enabled"] != false);
        }
        if styles[kind]["sentence_highlight_color"].is_null() {
            styles[kind]["sentence_highlight_color"] =
                json!(color(&settings["sentence_highlight_color"], "#60a5fa"));
        }
    }
    clean(&styles)
}
#[tauri::command]
pub async fn popup_style_action(
    app: tauri::AppHandle,
    action: String,
    kind: String,
    value: Option<Value>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !["translation", "ocr_only", "dynamic"].contains(&kind.as_str()) {
            return Err("小窗类型无效".into());
        }
        if action == "fonts" {
            return Ok(json!({"families": fonts::installed()}));
        }
        let value = value.unwrap_or_default();
        if ["list", "create", "update", "rename", "delete"].contains(&action.as_str()) {
            return presets::manage(&app, &action, &kind, &value);
        }
        if action == "export" {
            let clean_style = clean(&json!({&kind:value["style"]}));
            let controls = crate::toolbar::clean(&json!({&kind:value["controls"]}))?;
            let path = rfd::FileDialog::new()
                .set_file_name(format!("paperbridge-{kind}-style.json"))
                .add_filter("JSON", &["json"])
                .save_file()
                .ok_or("已取消")?;
            crate::config::atomic(
                &path,
                &json!({"format":"paperbridge-popup-style","version":1,
                "kind":kind,"style":clean_style[&kind],"controls":controls[&kind]}),
            )?;
            return Ok(json!({"path":path}));
        }
        if action != "import" {
            return Err("样式预设操作无效".into());
        }
        let path = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
            .ok_or("已取消")?;
        if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 65536 {
            return Err("样式预设文件不能超过 64 KB".into());
        }
        let doc: Value = serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|_| "样式预设格式无效")?;
        validate_preset(&doc, &kind)
    })
    .await
    .map_err(|e| e.to_string())?
}
fn validate_preset(doc: &Value, kind: &str) -> Result<Value, String> {
    if doc["format"] != "paperbridge-popup-style"
        || doc["version"] != 1
        || !doc["style"].is_object()
        || !doc["controls"].is_array()
    {
        return Err("样式预设格式无效".into());
    }
    if doc["kind"] != kind {
        return Err("此预设属于其他小窗类型，请先切换小窗类型".into());
    }
    let styles = clean(&json!({kind:doc["style"]}));
    let controls = crate::toolbar::clean(&json!({kind:doc["controls"]}))?;
    Ok(json!({"style":styles[kind],"controls":controls[kind]}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sentence_highlight_migrates_once_and_survives_preset_roundtrip() {
        let legacy = json!({"sentence_highlight_enabled":false,"sentence_highlight_color":"#ee55aa","result_styles":{"translation":{"background":"#123456"}}});
        let mut styles = from_settings(&legacy);
        for kind in ["translation", "ocr_only", "dynamic"] {
            assert_eq!(styles[kind]["sentence_highlight_enabled"], false);
            assert_eq!(styles[kind]["sentence_highlight_color"], "#ee55aa");
        }
        styles["dynamic"]["sentence_highlight_enabled"] = json!(true);
        styles["dynamic"]["sentence_highlight_color"] = json!("#1234ff");
        let changed_main = json!({"sentence_highlight_enabled":true,"sentence_highlight_color":"#aabbcc","result_styles":styles});
        let independent = from_settings(&changed_main);
        assert_eq!(
            independent["translation"]["sentence_highlight_enabled"],
            false
        );
        assert_eq!(
            independent["translation"]["sentence_highlight_color"],
            "#ee55aa"
        );
        let document = json!({"format":"paperbridge-popup-style","version":1,"kind":"dynamic","style":independent["dynamic"],"controls":crate::toolbar::defaults()["dynamic"]});
        let decoded = validate_preset(&document, "dynamic").unwrap();
        assert_eq!(decoded["style"]["sentence_highlight_enabled"], true);
        assert_eq!(decoded["style"]["sentence_highlight_color"], "#1234ff");
        assert_eq!(
            clean(&json!({"dynamic":{"sentence_highlight_color":"bad"}}))["dynamic"]
                ["sentence_highlight_color"],
            "#60a5fa"
        );
    }
    #[test]
    fn preset_roundtrip_keeps_colors_and_rejects_untyped_files() {
        let mut styles = defaults();
        styles["dynamic"]["source"]["color"] = json!("#123456");
        styles["dynamic"]["border"] = json!("#335577");
        styles["dynamic"]["border_opacity"] = json!(30);
        styles["dynamic"]["window_shadow"] = json!(false);
        styles["dynamic"]["source"]["border_opacity"] = json!(0);
        let document = json!({"format":"paperbridge-popup-style","version":1,"kind":"dynamic","style":styles["dynamic"],"controls":crate::toolbar::defaults()["dynamic"]});
        let decoded: Value =
            serde_json::from_slice(&serde_json::to_vec(&document).unwrap()).unwrap();
        let result = validate_preset(&decoded, "dynamic").unwrap();
        assert_eq!(result["style"]["source"]["color"], "#123456");
        assert_eq!(result["style"]["border"], "#335577");
        assert_eq!(result["style"]["border_opacity"], 30);
        assert_eq!(result["style"]["window_shadow"], false);
        assert_eq!(clean(&styles)["translation"]["window_shadow"], true);
        assert_eq!(result["style"]["source"]["border_opacity"], 0);
        assert!(validate_preset(
            &json!({"format":"paperbridge-popup-style","version":1,"kind":"dynamic"}),
            "dynamic"
        )
        .is_err());
        assert_eq!(opacity(&json!(-3)), 0);
        assert_eq!(opacity(&json!(55.5)), 56);
    }
    #[test]
    fn styles_are_independent_bounded_and_typed() {
        let v = clean(
            &json!({"translation":{"background":"#123456","source":{"font":"Example Font","opacity":999,"size":100}},"dynamic":{"preset_priority":true}}),
        );
        assert_eq!(v["translation"]["background"], "#123456");
        assert_eq!(v["ocr_only"]["background"], "#ffffff");
        assert_eq!(v["translation"]["source"]["opacity"], 100);
        assert_eq!(v["translation"]["source"]["size"], 100);
        assert_eq!(v["dynamic"]["preset_priority"], true);
        assert!(validate_preset(
            &json!({"format":"paperbridge-popup-style","version":1,"kind":"dynamic"}),
            "translation"
        )
        .is_err());
    }
}
