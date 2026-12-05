use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{Emitter, Manager};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ManagerView {
    category: String,
    engine: String,
    filter: String,
    query: String,
    service: String,
    preset_id: String,
    scroll_top: f64,
}
impl Default for ManagerView {
    fn default() -> Self {
        Self {
            category: "ocr".into(),
            engine: "rapidocr".into(),
            filter: "all".into(),
            query: String::new(),
            service: "openai".into(),
            preset_id: String::new(),
            scroll_top: 0.0,
        }
    }
}
impl ManagerView {
    fn normalized(mut self) -> Self {
        if !["ocr", "translation", "api"].contains(&self.category.as_str()) {
            self.category = "ocr".into();
        }
        let engines: &[&str] = if self.category == "translation" {
            &["hymt", "hymt3", "argos"]
        } else {
            &["rapidocr", "tesseract", "easyocr", "paddleocr", "windows"]
        };
        if !engines.contains(&self.engine.as_str()) {
            self.engine = engines[0].into();
        }
        if !["all", "installed", "available"].contains(&self.filter.as_str()) {
            self.filter = "all".into();
        }
        if ![
            "openai",
            "openai-compatible",
            "gemini",
            "anthropic",
            "deepl",
            "libretranslate",
            "lingva",
        ]
        .contains(&self.service.as_str())
        {
            self.service = "openai".into();
        }
        self.query = self.query.chars().take(200).collect();
        if self.preset_id.len() > 64
            || !self
                .preset_id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            self.preset_id.clear();
        }
        self.scroll_top = if self.scroll_top.is_finite() {
            self.scroll_top.clamp(0.0, 1_000_000.0)
        } else {
            0.0
        };
        self
    }
}
static MANAGER_VIEW: Mutex<Option<ManagerView>> = Mutex::new(None);
#[tauri::command]
pub fn model_manager_view() -> Result<ManagerView, String> {
    Ok(MANAGER_VIEW
        .lock()
        .map_err(|_| "模型管理状态锁定")?
        .clone()
        .unwrap_or_default())
}
#[tauri::command]
pub async fn open_model_manager(
    app: tauri::AppHandle,
    view: Option<ManagerView>,
) -> Result<(), String> {
    let view = view.unwrap_or_default().normalized();
    *MANAGER_VIEW.lock().map_err(|_| "模型管理状态锁定")? = Some(view.clone());
    app.clone()
        .run_on_main_thread(move || {
            if let Some(w) = app.get_webview_window("models") {
                let _ = w.emit("model-manager-view", &view);
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
                return;
            }
            let profile = crate::root().unwrap().join("webview-data");
            if let Err(e) = tauri::WebviewWindowBuilder::new(
                &app,
                "models",
                tauri::WebviewUrl::App("models.html".into()),
            )
            .title(crate::localization::text("研译 · 模型管理"))
            .inner_size(900.0, 660.0)
            .min_inner_size(620.0, 440.0)
            .decorations(false)
            .shadow(true)
            .theme(Some(tauri::Theme::Light))
            .data_directory(profile)
            .build()
            {
                use tauri::Emitter;
                let _ = app.emit("runtime-error", format!("无法打开模型管理：{e}"));
            }
        })
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn model_window_action(
    window: tauri::WebviewWindow,
    action: String,
    background_task: Option<bool>,
) -> Result<bool, String> {
    if window.label() != "models" {
        return Err("无效窗口".into());
    }
    match action.as_str() {
        "minimize" => window.minimize().map(|_| false),
        "maximize" => {
            let maximized = window.is_maximized().map_err(|e| e.to_string())?;
            (if maximized {
                window.unmaximize()
            } else {
                window.maximize()
            })
            .map(|_| !maximized)
        }
        "close" => {
            notify_background(window.app_handle(), background_task.unwrap_or(false));
            window.hide().map(|_| false)
        }
        "drag" => window.start_dragging().map(|_| false),
        _ => return Err("无效窗口操作".into()),
    }
    .map_err(|e| e.to_string())
}

pub fn notify_background(app: &tauri::AppHandle, queue_pending: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let job = crate::install_jobs::snapshot();
        if job["active"] != true && !queue_pending {
            return;
        }
        let paused = job["status"] == "paused" || job["status"] == "pausing";
        let _=app.emit("download-background",json!({"paused":paused,"target":job["target"].as_str().or_else(||job["progress"]["file"].as_str()).unwrap_or("")}));
    });
}

#[cfg(test)]
mod view_tests {
    use super::*;
    #[test]
    fn transfers_current_model_page_without_secrets() {
        let value = json!({"category":"translation","engine":"argos","filter":"available","query":"中文","service":"gemini","presetId":"api-example","scrollTop":144.0});
        let view: ManagerView = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(view.normalized()).unwrap(), value);
        let bad: ManagerView = serde_json::from_value(json!({"category":"unknown","engine":"invalid","filter":"invalid","service":"invalid","scrollTop":-5.0})).unwrap();
        let safe = bad.normalized();
        assert_eq!(safe.category, "ocr");
        assert_eq!(safe.engine, "rapidocr");
        assert_eq!(safe.filter, "all");
        assert_eq!(safe.scroll_top, 0.0);
    }
}
#[tauri::command]
pub async fn model_inventory() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(||{
  let mut v=crate::model_tools::status()?;let root=crate::root()?;let folder=root.join("translators/hymt");
  v["hymt_info"]=crate::hymt_models::inventory()?;
  v["hymt3_info"]=crate::hymt_models::inventory_for("hymt3")?;
  v["hymt_model"]=json!(folder.join("HY-MT1.5-1.8B-Q4_K_M.gguf").metadata().is_ok_and(|m|m.len()>1024*1024));
  v["hymt_runtime"]=json!(["llama-cli","llama-server"].iter().all(|n|folder.join(crate::system::executable(n)).is_file()));
  let manifest=root.join("models/easyocr/languages.json");
  let records=std::fs::read(manifest).ok().and_then(|b|serde_json::from_slice::<Value>(&b).ok()).unwrap_or(json!({}));
  v["easyocr_languages"]=json!(records.as_object().map(|o|o.iter().filter(|(_,r)|r["files"].as_array().is_some_and(|a|!a.is_empty()&&a.iter().all(|n|n.as_str().is_some_and(|n|std::path::Path::new(n).file_name().and_then(|x|x.to_str())==Some(n)&&root.join("models/easyocr/models").join(n).is_file())))).map(|(k,_)|k.clone()).collect::<Vec<_>>()).unwrap_or_default());
  let c=crate::config::public()?;let mut profiles=json!({});
  for id in ["openai","openai-compatible","gemini","anthropic","deepl","libretranslate","lingva"]{let profile=crate::providers::clean_profile(id,&c["api_providers"][id]).unwrap_or(json!({}));profiles[id]=json!({"profile":profile,"has_key":profile["url"].as_str().is_some_and(|url|!crate::providers::key(id,url).is_empty())});}
  v["providers"]=profiles;v["api_presets"]=crate::api_presets::public_list(&c);v["platform"]=json!(std::env::consts::OS);Ok(v)
 }).await.map_err(|e|e.to_string())?
}
fn remove_file(path: &std::path::Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let root = crate::root()?.canonicalize().map_err(|e| e.to_string())?;
    if path.is_symlink()
        || !path
            .canonicalize()
            .map_err(|e| e.to_string())?
            .starts_with(root)
    {
        return Err("模型路径不在当前程序目录，已取消删除".into());
    }
    std::fs::remove_file(path).map_err(|e| format!("模型文件无法删除：{e}"))
}
#[tauri::command]
pub async fn remove_model(engine: String, component: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = crate::model_tools::INSTALL
            .try_lock()
            .map_err(|_| "另一个模型任务正在运行")?;
        let root = crate::root()?;
        match engine.as_str() {
            "hymt" | "hymt3" => {
                let _update = crate::inference::begin_hymt_update_for(&engine);
                if component == "model" {
                    remove_file(&crate::hymt_models::model_path(
                        crate::hymt_models::default_model(&engine),
                    )?)?;
                } else if ["runtime", "cpu_runtime", "gpu_runtime"].contains(&component.as_str()) {
                    let folder =
                        crate::hymt_models::engine_folder_for(&engine, component == "gpu_runtime")?;
                    if folder.is_dir() {
                        for f in std::fs::read_dir(folder)
                            .map_err(|e| e.to_string())?
                            .flatten()
                        {
                            if f.path()
                                .extension()
                                .is_some_and(|x| x == "exe" || x == "dll")
                            {
                                remove_file(&f.path())?;
                            }
                        }
                    }
                } else {
                    if crate::hymt_models::engine_for_model(&component) != engine {
                        return Err("模型与翻译引擎不匹配".into());
                    }
                    remove_file(&crate::hymt_models::model_path(&component)?)?;
                }
            }
            "paddleocr" if component == "model" => crate::paddleocr_vl::remove_model()?,
            "tesseract" => {
                let code = match component.as_str() {
                    "en" => "eng",
                    "zh" => "chi_sim",
                    "zht" => "chi_tra",
                    "ja" => "jpn",
                    "ko" => "kor",
                    "de" => "deu",
                    "fr" => "fra",
                    "ru" => "rus",
                    "es" => "spa",
                    "it" => "ita",
                    "pt" => "por",
                    "ar" => "ara",
                    _ => return Err("不支持的语言包".into()),
                };
                crate::inference::restart_runtime("ocr");
                remove_file(&root.join(format!("models/tesseract/{code}.traineddata")))?;
            }
            "easyocr" => {
                if !crate::providers::language_exists(&component) {
                    return Err("无效语言".into());
                }
                crate::inference::restart_runtime("easyocr");
                crate::inference::runtime(
                    "installer",
                    json!({"action":"easyocr_remove","language":component}),
                )?;
            }
            _ => return Err("此组件随程序提供，不支持单独删除".into()),
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn save_provider(
    provider: String,
    profile: Value,
    key: String,
    select: bool,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let prepared = crate::providers::prepare(&provider, &profile, &key)?;
        let mut values = json!({"api_provider":{"id":provider,"profile":prepared["profile"]}});
        if select {
            values["translator_engine"] = json!(provider);
        }
        crate::config::save(values)?;
        if let Some(app) = crate::system::APP.get() {
            use tauri::Emitter;
            let _ = app.emit(
                "provider-saved",
                json!({"id":provider,"profile":prepared["profile"],"selected":select}),
            );
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn remove_provider_key(provider: String, profile: Value) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = crate::providers::clean_profile(&provider, &profile)?;
        crate::providers::forget_key(&provider, p["url"].as_str().unwrap())
    })
    .await
    .map_err(|e| e.to_string())?
}
