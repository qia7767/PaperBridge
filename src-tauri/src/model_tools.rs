use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
pub static INSTALL: Mutex<()> = Mutex::new(());
pub fn select_existing(engine: &str, path: &Path) -> Result<Value, String> {
    let (action, key) = match engine {
        "easyocr" => ("check_easyocr", "easyocr_python_path"),
        "tesseract" => ("check_tesseract", "tesseract_path"),
        _ => return Err("不支持的 OCR 引擎".into()),
    };
    let result =
        crate::inference::runtime("installer", json!({"action":action,"executable":path}))?;
    if engine == "easyocr" {
        crate::inference::restart_runtime("easyocr");
    }
    crate::config::save(json!({(key):path}))?;
    Ok(result)
}
pub fn tesseract_path() -> Option<PathBuf> {
    let root = crate::root().ok()?;
    let configured = crate::config::read()
        .ok()
        .and_then(|v| v["tesseract_path"].as_str().map(PathBuf::from));
    configured.filter(|p| p.is_file()).or_else(|| {
        let p = root
            .join("engines/tesseract")
            .join(crate::system::executable("tesseract"));
        p.is_file().then_some(p)
    })
}
pub fn status() -> Result<Value, String> {
    let root = crate::root()?;
    let easy_python = crate::system::easy_python()?;
    let external_easy = crate::config::read()?["easyocr_python_path"]
        .as_str()
        .is_some_and(|s| !s.is_empty() && Path::new(s).is_file());
    let easy_ready = easy_python.is_file()
        && (external_easy
            || (root.join("models/easyocr/.ready.json").is_file()
                && root.join("models/easyocr/site-packages/easyocr").is_dir()));
    let windows = crate::system::windows_languages();
    let paddle = crate::paddleocr_vl::status()?;
    let folder = root.join("models/tesseract");
    let tess = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "traineddata"))
        .filter_map(|e| {
            e.path()
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"paddleocr_info":paddle,"paddleocr":paddle["paddleocr"],"paddleocr_cpu":paddle["paddleocr_cpu"],"paddleocr_cuda":paddle["paddleocr_cuda"],"paddleocr_external":paddle["paddleocr_external"],"paddleocr_device":paddle["paddleocr_device"],"paddleocr_model":paddle["paddleocr_model"],"paddleocr_size":paddle["paddleocr_size"],"hymt":crate::inference::hymt_installed(),"hymt3":crate::inference::hymt_installed_for("hymt3"),"rapidocr":crate::system::runtime_path()?.is_file(),"easyocr":easy_ready,"easyocr_program":if easy_ready {Some(easy_python)}else{None},"tesseract":tesseract_path(),"tesseract_languages":tess,"windows_languages":windows,"windows_pending":crate::windows_packages::pending_languages()}),
    )
}
fn download(
    _app: &tauri::AppHandle,
    url: &str,
    path: &Path,
    sha: Option<&str>,
) -> Result<(), String> {
    crate::inference::runtime(
        "installer",
        json!({"action":"download_file","url":url,"path":path,"sha256":sha}),
    )?;
    Ok(())
}
fn install_hymt(app: &tauri::AppHandle, engine: &str, component: &str) -> Result<(), String> {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        return Err("自动安装当前支持 Windows x64；其他平台可手动放入对应的 llama.cpp 引擎".into());
    }
    if ["cpu_runtime", "gpu_runtime"].contains(&component) {
        let gpu = component == "gpu_runtime";
        if crate::hymt_models::engine_installed_for(engine, gpu) {
            return Ok(());
        }
        let (archive, sha) = crate::hymt_models::engine_release(gpu);
        let path = crate::root()?.join("data/downloads").join(archive);
        download(
            app,
            &format!("https://github.com/ggml-org/llama.cpp/releases/download/b9048/{archive}"),
            &path,
            Some(sha),
        )?;
        let folder = crate::hymt_models::engine_folder_for(engine, gpu)?;
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let active_gpu = crate::model_lifecycle::active_selection(engine)
            .map(|v| v["hymt_device"].as_str().unwrap_or("cpu") != "cpu");
        let update =
            (active_gpu == Some(gpu)).then(|| crate::inference::begin_hymt_update_for(engine));
        crate::inference::runtime(
            "installer",
            json!({"action":"extract_runtime","archive":path,"destination":folder}),
        )?;
        drop(update);
        // Installing a backend does not preload a pending model.
    } else {
        if crate::hymt_models::engine_for_model(component) != engine {
            return Err("模型与翻译引擎不匹配".into());
        }
        crate::hymt_models::ensure_compatible(component)?;
        let m = crate::hymt_models::model(component)?;
        if crate::hymt_models::installed(component) {
            return Ok(());
        }
        let url = format!(
            "https://huggingface.co/{}/resolve/{}/{}?download=true",
            m["repo"].as_str().unwrap(),
            m["revision"].as_str().unwrap(),
            m["file"].as_str().unwrap()
        );
        download(
            app,
            &url,
            &crate::hymt_models::model_path(component)?,
            m["sha256"].as_str(),
        )?;
    }
    Ok(())
}
#[tauri::command]
pub async fn model_tool(
    app: tauri::AppHandle,
    action: String,
    language: Option<String>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move||{if action=="status"{return status()}if action=="easyocr_catalog"{return Ok(json!({"languages":["af", "az", "bs", "cs", "cy", "da", "de", "en", "es", "et", "fr", "ga", "hr", "hu", "id", "is", "it", "ku", "la", "lt", "lv", "mi", "ms", "mt", "nl", "nb", "oc", "pi", "pl", "pt", "ro", "rs_latin", "sk", "sl", "sq", "sv", "sw", "tl", "tr", "uz", "vi", "ar", "fa", "ug", "ur", "ru", "rs_cyrillic", "be", "bg", "uk", "mn", "abq", "ady", "kbd", "ava", "dar", "inh", "che", "lbe", "lez", "tab", "tjk", "hi", "mr", "ne", "bh", "mai", "ang", "bho", "mah", "sck", "new", "gom", "sa", "bgc", "bn", "as", "mni", "th", "zh", "zht", "ja", "ko", "ta", "te", "kn"]}));}let _guard=INSTALL.try_lock().map_err(|_|"另一个模型任务正在运行")?;let root=crate::root()?;let managed=["paddleocr_gguf_cpu_install","paddleocr_gguf_gpu_install","paddleocr_cpu_install","paddleocr_cuda_install","paddleocr_model_install","tesseract_install","tesseract_language","easyocr_install","easyocr_language","hymt_install","hymt_cpu_install","hymt_gpu_install","hymt_model_install","hymt3_install","hymt3_cpu_install","hymt3_gpu_install","hymt3_model_install"].contains(&action.as_str());let work=||{match action.as_str(){
"windows_install"|"windows_remove"=>{let codes=language.as_deref().ok_or("请选择 OCR 语言")?.split(',').map(str::to_owned).collect::<Vec<_>>();let operation=if action=="windows_install"{"install"}else{"remove"};let result=crate::windows_packages::manage(operation,&codes)?;let mut value=status()?;value["restart_required"]=result["restart_required"].clone();return Ok(value);},
"windows_settings"=>{crate::system::open_language_settings()?;},
"tesseract_path"=>{let path=rfd::FileDialog::new().set_title(crate::localization::text("选择电脑上已有的 Tesseract 程序")).pick_file().ok_or("已取消")?;if path.file_name().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case(&crate::system::executable("tesseract"))){return Err("请选择 Tesseract 可执行程序".into())}return select_existing("tesseract",&path);},
"tesseract_install"=>{let result=crate::inference::runtime("installer",json!({"action":"install_tesseract"}))?;let path=result["path"].as_str().ok_or("引擎安装未返回程序路径")?;crate::config::save(json!({"tesseract_path":path}))?;},
"tesseract_check"=>{let path=tesseract_path().ok_or("请先安装 Tesseract 引擎")?;return crate::inference::runtime("installer",json!({"action":"check_tesseract","executable":path}));},
"tesseract_language"=>{let lang=language.as_deref().ok_or("请选择语言")?;let (code,sha)=match lang{"en"=>("eng","7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2"),"zh"=>("chi_sim","a5fcb6f0db1e1d6d8522f39db4e848f05984669172e584e8d76b6b3141e1f730"),"zht"=>("chi_tra","529c5b5797d64b126065cd55f2bb4c7fd7b15790798091b1ff259941a829330b"),"ja"=>("jpn","1f5de9236d2e85f5fdf4b3c500f2d4926f8d9449f28f5394472d9e8d83b91b4d"),"ko"=>("kor","6b85e11d9bbf07863b97b3523b1b112844c43e713df8b66418a081fd1060b3b2"),"de"=>("deu","19d219bbb6672c869d20a9636c6816a81eb9a71796cb93ebe0cb1530e2cdb22d"),"fr"=>("fra","ced037562e8c80c13122dece28dd477d399af80911a28791a66a63ac1e3445ca"),"ru"=>("rus","e16e5e036cce1d9ec2b00063cf8b54472625b9e14d893a169e2b0dedeb4df225"),"es"=>("spa","6f2e04d02774a18f01bed44b1111f2cd7f3ba7ac9dc4373cd3f898a40ea6b464"),"it"=>("ita","b8f89e1e785118dac4d51ae042c029a64edb5c3ee42ef73027a6d412748d8827"),"pt"=>("por","c4932b937207a9514b7514d518b931a99938c02a28a5a5a553f8599ed58b7deb"),"ar"=>("ara","e3206d3dc87fd50c24a0fb9f01838615911d25168f4e64415244b67d2bb3e729"),_=>return Err("此语言暂不支持 Tesseract 下载".into())};download(&app,&format!("https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/4.1.0/{code}.traineddata"),&root.join(format!("models/tesseract/{code}.traineddata")),Some(sha))?;},
"paddleocr_gguf_cpu_install"=>crate::paddleocr_vl::install("gguf_cpu")?,
"paddleocr_gguf_gpu_install"=>crate::paddleocr_vl::install("gguf_gpu")?,
"paddleocr_cpu_install"=>crate::paddleocr_vl::install("cpu")?,
"paddleocr_cuda_install"=>crate::paddleocr_vl::install("cuda")?,
"paddleocr_model_install"=>crate::paddleocr_vl::install(language.as_deref().unwrap_or("bf16"))?,
"paddleocr_path"=>{let path=rfd::FileDialog::new().set_title(crate::localization::text("选择已有 Python 程序")).pick_file().ok_or("已取消")?;crate::paddleocr_vl::select_python(&path)?;},
"paddleocr_check"=>{if crate::paddleocr_vl::profile()?["paddleocr_vl_model_id"].as_str().unwrap_or("bf16").starts_with("gguf-") { let gpu=crate::paddleocr_vl::device()?!="cpu";return if crate::hymt_models::engine_installed_for("paddleocr",gpu) {Ok(json!({"version":"llama.cpp · b9048"}))}else{Err("请先安装对应的 PaddleOCR GGUF 推理引擎".into())};}return crate::inference::runtime("paddleocr-setup",json!({"action":"check","executable":crate::paddleocr_vl::python(false)?,"device":crate::paddleocr_vl::device()?}));},
"easyocr_install"=>{crate::inference::restart_runtime("easyocr");crate::inference::runtime("installer",json!({"action":"install_easyocr"}))?;crate::config::save(json!({"easyocr_python_path":""}))?;},
"easyocr_path"=>{let path=rfd::FileDialog::new().set_title(crate::localization::text("选择已有 EasyOCR 环境中的 Python 程序")).pick_file().ok_or("已取消")?;return select_existing("easyocr",&path);},
"easyocr_check"=>{return crate::inference::runtime("installer",json!({"action":"check_easyocr","executable":crate::system::easy_python()?}));},
"easyocr_catalog"=>{return crate::inference::runtime("easyocr",json!({"action":"easyocr_catalog"}));},
"easyocr_language"=>{let lang=language.as_deref().ok_or("请选择语言")?;if !crate::providers::language_exists(lang){return Err("语言无效".into())}crate::inference::runtime("easyocr",json!({"action":"easyocr_prepare","language":lang}))?;},
"hymt3_cpu_install"=>install_hymt(&app,"hymt3","cpu_runtime")?,
"hymt3_gpu_install"=>install_hymt(&app,"hymt3","gpu_runtime")?,
"hymt3_model_install"=>install_hymt(&app,"hymt3",language.as_deref().ok_or("请选择 HY-MT3 模型")?)?,
"hymt3_install"=>{install_hymt(&app,"hymt3","cpu_runtime")?;install_hymt(&app,"hymt3",crate::hymt_models::DEFAULT_MODEL3)?;},
"hymt_cpu_install"=>install_hymt(&app,"hymt","cpu_runtime")?,
"hymt_gpu_install"=>install_hymt(&app,"hymt","gpu_runtime")?,
"hymt_model_install"=>install_hymt(&app,"hymt",language.as_deref().ok_or("请选择 HY-MT1.5 模型")?)?,
"hymt_install"=>{install_hymt(&app,"hymt","cpu_runtime")?;install_hymt(&app,"hymt",crate::hymt_models::DEFAULT_MODEL)?;},
_=>return Err("模型操作无效".into())}status()};if managed{let target=installation_target(&action,language.as_deref());crate::install_jobs::run_named(&action,&target,work)}else{work()}}).await.map_err(|e|e.to_string())?
}

fn installation_target(action: &str, language: Option<&str>) -> String {
    match action {
        "hymt_model_install" | "hymt3_model_install" => language
            .and_then(|id| crate::hymt_models::model(id).ok())
            .and_then(|m| m["name"].as_str())
            .unwrap_or("HY-MT")
            .to_owned(),
        "hymt3_cpu_install" => "HY-MT3 · CPU 推理引擎".into(),
        "hymt3_gpu_install" => "HY-MT3 · GPU 推理引擎".into(),
        "hymt3_install" => "HY-MT3".into(),
        "hymt_cpu_install" => "HY-MT1.5 · CPU 推理引擎".into(),
        "hymt_gpu_install" => "HY-MT1.5 · GPU 推理引擎".into(),
        "hymt_install" => "HY-MT1.5".into(),
        "tesseract_install" => "Tesseract 引擎".into(),
        "easyocr_install" => "EasyOCR CPU 引擎".into(),
        "paddleocr_gguf_cpu_install" => "PaddleOCR-VL · llama.cpp CPU".into(),
        "paddleocr_gguf_gpu_install" => "PaddleOCR-VL · llama.cpp Vulkan".into(),
        "paddleocr_cpu_install" => "PaddleOCR-VL · CPU".into(),
        "paddleocr_cuda_install" => "PaddleOCR-VL · NVIDIA GPU".into(),
        "paddleocr_model_install" => language.and_then(|id|crate::paddleocr_vl::model(id).ok()).and_then(|m|m["name"].as_str().map(str::to_owned)).unwrap_or_else(||"PaddleOCR-VL-1.8 · BF16".into()),
        "tesseract_language" => format!("Tesseract · {}", language.unwrap_or("")),
        "easyocr_language" => format!("EasyOCR · {}", language.unwrap_or("")),
        _ => action.into(),
    }
}
