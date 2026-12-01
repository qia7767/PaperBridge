use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, LazyLock, Mutex,
    },
};
use tauri::Emitter;
static CANCEL: LazyLock<Mutex<HashMap<String, Arc<AtomicBool>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
fn path(id: &str) -> Result<std::path::PathBuf, String> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("工作区标识无效".into());
    }
    Ok(crate::root()?
        .join("data/workspaces")
        .join(format!("{id}.json")))
}
pub fn load(id: &str) -> Result<Value, String> {
    serde_json::from_slice(&std::fs::read(path(id)?).map_err(|e| e.to_string())?)
        .map_err(|_| "工作区文件格式无效".into())
}
#[tauri::command]
pub async fn document_open() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let file = rfd::FileDialog::new()
            .add_filter(
                crate::localization::text("文档"),
                &["pdf", "docx", "txt", "md"],
            )
            .pick_file()
            .ok_or("已取消")?;
        let mut v =
            crate::inference::runtime("documents", json!({"action":"document_read","path":file}))?;
        let id = crate::id();
        v["id"] = json!(id);
        crate::config::atomic(&path(&id)?, &v)?;
        Ok(v)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn document_workspaces() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
    let folder = crate::root()?.join("data/workspaces");
    let mut rows = Vec::new();
    if let Ok(files) = std::fs::read_dir(folder) {
        for f in files.flatten() {
            if f.path().extension().is_none_or(|e| e != "json") {
                continue;
            }
            if let Ok(b) = std::fs::read(f.path()) {
                if let Ok(v) = serde_json::from_slice::<Value>(&b) {
                    rows.push(json!({"id":v["id"],"name":v["name"],"blocks":v["blocks"].as_array().map(Vec::len).unwrap_or(0)}))
                }
            }
        }
    }
    Ok(json!(rows))

    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn document_load(id: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || load(&id))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn document_cancel(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(flag) = CANCEL.lock().map_err(|_| "文档任务锁定")?.get(&id) {
            flag.store(true, Ordering::Relaxed)
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn document_translate(
    app: tauri::AppHandle,
    id: String,
    source: String,
    target: String,
    engine: Option<String>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let flag = Arc::new(AtomicBool::new(false));
        {
            let mut map = CANCEL.lock().map_err(|_| "文档任务锁定")?;
            if map.contains_key(&id) {
                return Err("此文档已经在翻译".into());
            }
            map.insert(id.clone(), flag.clone());
        }
        let result = (|| {
            let mut workspace = load(&id)?;
            let total = workspace["blocks"]
                .as_array()
                .ok_or("文档没有可翻译的段落")?
                .len();
            let identity = format!(
                "{source}|{target}|{}|terms:{}",
                engine.as_deref().unwrap_or("default"),
                crate::glossary::fingerprint()?
            );
            for i in 0..total {
                if flag.load(Ordering::Relaxed) {
                    break;
                }
                let b = &workspace["blocks"][i];
                if b["translation_identity"] == identity
                    && b["translated"].as_str().is_some_and(|s| !s.is_empty())
                {
                    continue;
                }
                let text = b["text"].as_str().unwrap_or("").to_owned();
                let value =
                    crate::inference::translate(&text, &source, &target, engine.as_deref(), false);
                let b = &mut workspace["blocks"][i];
                match value {
                    Ok(v) => {
                        b["translated"] = json!(v);
                        b["translation_source"] = json!(source);
                        b["translation_target"] = json!(target);
                        b["translation_identity"] = json!(identity);
                        b.as_object_mut().unwrap().remove("error");
                    }
                    Err(e) => b["error"] = json!(e),
                }
                let _ = app.emit(
                    "document-progress",
                    json!({"id":id,"done":i+1,"total":total,"block":b}),
                );
                crate::config::atomic(&path(&id)?, &workspace)?;
            }
            workspace["cancelled"] = json!(flag.load(Ordering::Relaxed));
            crate::config::atomic(&path(&id)?, &workspace)?;
            Ok(workspace)
        })();
        CANCEL.lock().unwrap().remove(&id);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn document_export(id: String, bilingual: bool) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move||{let v=load(&id)?;if v["blocks"].as_array().is_none_or(|a|!a.iter().any(|b|b["translated"].as_str().is_some_and(|s|!s.is_empty()))){return Err("请先翻译文档后再导出".into())}let stem=std::path::Path::new(v["name"].as_str().unwrap_or("document")).file_stem().and_then(|s|s.to_str()).unwrap_or("document");let file=rfd::FileDialog::new().set_file_name(format!("{stem}-{}.docx",crate::localization::text("译文"))).add_filter("Word",&["docx"]).add_filter("PDF",&["pdf"]).add_filter(crate::localization::text("文本"),&["txt"]).add_filter(crate::localization::text("网页"),&["html"]).add_filter("JSON",&["json"]).save_file().ok_or("已取消")?;crate::inference::runtime("documents",json!({"action":"document_export","path":file,"source_path":v["path"],"blocks":v["blocks"],"bilingual":bilingual}))}).await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub async fn document_update(
    id: String,
    index: usize,
    text: String,
    translated: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = CANCEL.lock().map_err(|_| "文档任务锁定")?;
        if _guard.contains_key(&id) {
            return Err("请先暂停翻译再编辑段落".into());
        }
        if text.len() > 200000 || translated.len() > 400000 {
            return Err("段落过长".into());
        }
        let mut v = load(&id)?;
        let b = v["blocks"]
            .as_array_mut()
            .and_then(|b| b.get_mut(index))
            .ok_or("段落不存在")?;
        if b["text"].as_str() != Some(&text) {
            if let Some(o) = b.as_object_mut() {
                o.remove("translation_identity");
            }
        }
        b["text"] = json!(text);
        b["translated"] = json!(translated);
        crate::config::atomic(&path(&id)?, &v)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn open_documents(app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("documents") {
        w.show().map_err(|e| e.to_string())?;
        w.set_focus().map_err(|e| e.to_string())?;
        return Ok(());
    }
    tauri::WebviewWindowBuilder::new(
        &app,
        "documents",
        tauri::WebviewUrl::App("documents.html".into()),
    )
    .title(crate::localization::text("研译 · 文档翻译"))
    .inner_size(980.0, 700.0)
    .min_inner_size(700.0, 450.0)
    .theme(Some(tauri::Theme::Light))
    .data_directory(crate::root()?.join("webview-data"))
    .build()
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn document_remove(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = CANCEL.lock().map_err(|_| "文档任务锁定")?;
        if _guard.contains_key(&id) {
            return Err("请先暂停翻译".into());
        }
        std::fs::remove_file(path(&id)?).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
