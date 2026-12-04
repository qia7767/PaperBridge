//! Native OCR caches; model lifetimes use the same leases as the subprocess engines.
use serde_json::{json, Value};

pub fn tesseract_available() -> bool {
    #[cfg(windows)]
    {
        return crate::model_tools::tesseract_path()
            .and_then(|p| p.parent().map(|p| p.join("libtesseract-5.dll")))
            .is_some_and(|p| p.is_file());
    }
    #[cfg(not(windows))]
    {
        false
    }
}
pub fn loaded(key: &str) -> bool {
    #[cfg(windows)]
    {
        return match key {
            "windowsocr" => crate::system::windows_ocr_backend::loaded(),
            "tesseract" => tesseract::loaded(),
            _ => false,
        };
    }
    #[cfg(not(windows))]
    {
        let _ = key;
        false
    }
}
pub fn unload(key: &str) {
    #[cfg(windows)]
    match key {
        "windowsocr" => crate::system::windows_ocr_backend::unload(),
        "tesseract" => tesseract::unload(),
        _ => {}
    }
    #[cfg(not(windows))]
    let _ = key;
}
pub fn release(config: &Value) {
    #[cfg(windows)]
    {
        crate::system::windows_ocr_backend::release(config);
        tesseract::release(config);
    }
    #[cfg(not(windows))]
    let _ = config;
}
pub fn warm(key: &str, language: &str, ticket: u64) -> Result<(), String> {
    if !crate::model_lifecycle::valid(key, ticket) {
        return Err("已取消加载".into());
    }
    #[cfg(windows)]
    let result = match key {
        "windowsocr" => crate::system::windows_ocr_backend::warm(language),
        "tesseract" => tesseract::warm(language),
        _ => Err("此引擎无需常驻模型".into()),
    };
    #[cfg(not(windows))]
    let result = {
        let _ = language;
        Err("此引擎无需常驻模型".into())
    };
    if !crate::model_lifecycle::valid(key, ticket) {
        return Err("已取消加载".into());
    }
    if result.is_err() {
        unload(key);
    }
    result
}
pub fn recognize(frame: &crate::capture::Frame, language: &str) -> Result<Value, String> {
    #[cfg(windows)]
    {
        return tesseract::recognize(frame, language);
    }
    #[cfg(not(windows))]
    {
        let _ = (frame, language);
        Err("此引擎无需常驻模型".into())
    }
}

#[cfg(windows)]
mod tesseract {
    use super::*;
    use std::{
        collections::{BTreeMap, HashMap},
        ffi::{c_char, c_void, CStr, CString},
        path::PathBuf,
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc, LazyLock, Mutex,
        },
    };
    type Handle = *mut c_void;
    struct Api {
        create: unsafe extern "C" fn() -> Handle,
        init: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> i32,
        image: unsafe extern "C" fn(Handle, *const u8, i32, i32, i32, i32),
        recognize: unsafe extern "C" fn(Handle, Handle) -> i32,
        tsv: unsafe extern "C" fn(Handle, i32) -> *mut c_char,
        clear: unsafe extern "C" fn(Handle),
        end: unsafe extern "C" fn(Handle),
        delete: unsafe extern "C" fn(Handle),
        text_delete: unsafe extern "C" fn(*mut c_char),
        _library: libloading::Library,
    }
    struct Engine {
        handle: Handle,
        api: Arc<Api>,
    }
    // Each TessBaseAPI is accessed serially under CACHE; function pointers retain their DLL via Arc.
    unsafe impl Send for Engine {}
    impl Drop for Engine {
        fn drop(&mut self) {
            unsafe {
                (self.api.end)(self.handle);
                (self.api.delete)(self.handle);
            }
        }
    }
    #[derive(Default)]
    struct Cache {
        library: Option<(PathBuf, Arc<Api>)>,
        engines: HashMap<String, Engine>,
    }
    static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(Cache::default()));
    static LOADED: AtomicBool = AtomicBool::new(false);
    #[cfg(test)]
    static ALLOCATIONS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    #[cfg(test)]
    pub fn allocations() -> usize {
        ALLOCATIONS.load(Ordering::Relaxed)
    }
    pub fn loaded() -> bool {
        LOADED.load(Ordering::Acquire)
    }
    pub fn unload() {
        if let Ok(mut cache) = CACHE.lock() {
            *cache = Cache::default();
            LOADED.store(false, Ordering::Release);
        }
    }
    pub fn release(config: &Value) {
        if let Ok(mut cache) = CACHE.try_lock() {
            if crate::model_lifecycle::claim_automatic_release("tesseract", config) {
                *cache = Cache::default();
                LOADED.store(false, Ordering::Release);
            }
        }
    }
    fn code(language: &str) -> &str {
        match language {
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
            _ => language,
        }
    }
    fn engine<'a>(cache: &'a mut Cache, language: &str) -> Result<&'a mut Engine, String> {
        let path = crate::model_tools::tesseract_path()
            .and_then(|p| p.parent().map(|p| p.join("libtesseract-5.dll")))
            .ok_or("请先安装 Tesseract 运行时")?;
        if cache.library.as_ref().is_none_or(|(old, _)| *old != path) {
            *cache = Cache::default();
            LOADED.store(false, Ordering::Release);
            // Resolve dependencies beside the selected engine, without modifying PATH or the DLL search path globally.
            let library: libloading::Library =
                unsafe { libloading::os::windows::Library::load_with_flags(&path, 0x100 | 0x1000) }
                    .map_err(|e| e.to_string())?
                    .into();
            let api = unsafe {
                Api {
                    create: *library
                        .get(b"TessBaseAPICreate\0")
                        .map_err(|e| e.to_string())?,
                    init: *library
                        .get(b"TessBaseAPIInit3\0")
                        .map_err(|e| e.to_string())?,
                    image: *library
                        .get(b"TessBaseAPISetImage\0")
                        .map_err(|e| e.to_string())?,
                    recognize: *library
                        .get(b"TessBaseAPIRecognize\0")
                        .map_err(|e| e.to_string())?,
                    tsv: *library
                        .get(b"TessBaseAPIGetTsvText\0")
                        .map_err(|e| e.to_string())?,
                    clear: *library
                        .get(b"TessBaseAPIClear\0")
                        .map_err(|e| e.to_string())?,
                    end: *library
                        .get(b"TessBaseAPIEnd\0")
                        .map_err(|e| e.to_string())?,
                    delete: *library
                        .get(b"TessBaseAPIDelete\0")
                        .map_err(|e| e.to_string())?,
                    text_delete: *library
                        .get(b"TessDeleteText\0")
                        .map_err(|e| e.to_string())?,
                    _library: library,
                }
            };
            cache.library = Some((path, Arc::new(api)));
        }
        let language = code(language);
        if !cache.engines.contains_key(language) {
            let api = cache.library.as_ref().unwrap().1.clone();
            let data = CString::new(
                crate::root()?
                    .join("models/tesseract")
                    .to_string_lossy()
                    .as_bytes(),
            )
            .map_err(|e| e.to_string())?;
            let lang = CString::new(language).map_err(|e| e.to_string())?;
            let handle = unsafe { (api.create)() };
            if handle.is_null() {
                return Err("Tesseract 识别失败，请检查语言包".into());
            }
            let engine = Engine { handle, api };
            if unsafe { (engine.api.init)(handle, data.as_ptr(), lang.as_ptr()) } != 0 {
                return Err("Tesseract 识别失败，请检查语言包".into());
            }
            #[cfg(test)]
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            if cache.engines.len() >= 4 {
                cache.engines.clear();
            }
            cache.engines.insert(language.into(), engine);
            LOADED.store(true, Ordering::Release);
        }
        Ok(cache.engines.get_mut(language).unwrap())
    }
    pub fn warm(language: &str) -> Result<(), String> {
        let mut cache = CACHE.lock().map_err(|_| "模型状态锁定")?;
        engine(&mut cache, language).map(|_| ())
    }
    pub fn recognize(frame: &crate::capture::Frame, language: &str) -> Result<Value, String> {
        if frame.width == 0
            || frame.height == 0
            || frame.width > i32::MAX as u32 / 4
            || frame.height > i32::MAX as u32
            || (frame.width as usize)
                .checked_mul(frame.height as usize)
                .and_then(|n| n.checked_mul(4))
                != Some(frame.pixels.len())
        {
            return Err("图片数据无效".into());
        }
        let mut cache = CACHE.lock().map_err(|_| "模型状态锁定")?;
        let engine = engine(&mut cache, language)?;
        let result = unsafe {
            (engine.api.image)(
                engine.handle,
                frame.pixels.as_ptr(),
                frame.width as i32,
                frame.height as i32,
                4,
                frame.width as i32 * 4,
            );
            if (engine.api.recognize)(engine.handle, std::ptr::null_mut()) != 0 {
                (engine.api.clear)(engine.handle);
                return Err("Tesseract 识别失败，请检查语言包".into());
            }
            let text = (engine.api.tsv)(engine.handle, 0);
            if text.is_null() {
                (engine.api.clear)(engine.handle);
                return Err("Tesseract 识别失败，请检查语言包".into());
            }
            let value = CStr::from_ptr(text).to_string_lossy().into_owned();
            (engine.api.text_delete)(text);
            (engine.api.clear)(engine.handle);
            value
        };
        Ok(parse_tsv(&result))
    }
    fn parse_tsv(text: &str) -> Value {
        let mut lines: BTreeMap<(String, String, String), Vec<(f64, f64, f64, f64, String)>> =
            BTreeMap::new();
        for line in text.lines().skip(1) {
            let fields: Vec<_> = line.splitn(12, '\t').collect();
            if fields.len() != 12 || fields[11].trim().is_empty() {
                continue;
            }
            let position: Option<Vec<f64>> = fields[6..10].iter().map(|s| s.parse().ok()).collect();
            let Some(p) = position else { continue };
            lines
                .entry((fields[2].into(), fields[3].into(), fields[4].into()))
                .or_default()
                .push((p[0], p[1], p[2], p[3], fields[11].trim().into()));
        }
        let mut rows: Vec<_> = lines
            .into_values()
            .map(|words| {
                let x = words.iter().map(|w| w.0).fold(f64::INFINITY, f64::min);
                let y = words.iter().map(|w| w.1).fold(f64::INFINITY, f64::min);
                let right = words.iter().map(|w| w.0 + w.2).fold(0., f64::max);
                let bottom = words.iter().map(|w| w.1 + w.3).fold(0., f64::max);
                (
                    x,
                    y,
                    right,
                    bottom,
                    words
                        .iter()
                        .map(|w| w.4.as_str())
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            })
            .collect();
        rows.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
        json!({"text":rows.iter().map(|r|r.4.as_str()).collect::<Vec<_>>().join("\n"),"items":rows.iter().map(|r|json!({"box":[[r.0,r.1],[r.2,r.1],[r.2,r.3],[r.0,r.3]],"text":r.4,"confidence":1.0})).collect::<Vec<_>>()})
    }
    #[cfg(test)]
    mod tests {
        #[test]
        fn malformed_pixels_never_reach_the_native_library() {
            let frame = crate::capture::Frame {
                x: 0,
                y: 0,
                width: 5,
                height: 5,
                pixels: vec![0; 4],
            };
            assert_eq!(super::recognize(&frame, "en").unwrap_err(), "图片数据无效");
        }
        #[test]
        fn tsv_preserves_line_boxes_and_word_order() {
            let value=super::parse_tsv("level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n5\t1\t1\t1\t1\t1\t10\t20\t30\t10\t90\tPaper\n5\t1\t1\t1\t1\t2\t45\t20\t40\t10\t90\tBridge\n");
            assert_eq!(value["text"], "Paper Bridge");
            assert_eq!(value["items"][0]["box"][2], serde_json::json!([85.0, 30.0]));
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    #[ignore = "Requires an isolated PAPERBRIDGE_DATA_ROOT with an OCR test image, Tesseract DLL and English language data"]
    fn resident_native_ocr_roundtrip() {
        use super::*;
        let root = crate::root().unwrap();
        assert!(
            root.join("native-ocr-probe-root").is_file(),
            "Refuse to run outside the isolated OCR fixture"
        );
        let image = image::open(root.join("ocr-probe.png")).unwrap().to_rgba8();
        let frame = crate::capture::Frame {
            x: 0,
            y: 0,
            width: image.width(),
            height: image.height(),
            pixels: image.into_raw(),
        };
        let config = crate::config::defaults();
        for (key, engine) in [("tesseract", "Tesseract"), ("windowsocr", "Windows")] {
            crate::model_lifecycle::cancel(key);
            crate::model_lifecycle::session_opened("native-ocr-probe-window");
            let first = crate::capture::recognize_for(
                &frame,
                engine,
                "en",
                "zh",
                Some("native-ocr-probe-window"),
            )
            .unwrap();
            assert!(
                first["text"].as_str().unwrap().contains("123"),
                "{}: {:?}",
                engine,
                first
            );
            assert!(loaded(key));
            assert_eq!(crate::model_lifecycle::snapshot()[key], "loaded");
            let allocations = if key == "tesseract" {
                tesseract::allocations()
            } else {
                crate::system::windows_ocr_backend::allocations()
            };
            let second = crate::capture::recognize_for(
                &frame,
                engine,
                "en",
                "zh",
                Some("native-ocr-probe-window"),
            )
            .unwrap();
            assert_eq!(first["text"], second["text"]);
            assert_eq!(
                allocations,
                if key == "tesseract" {
                    tesseract::allocations()
                } else {
                    crate::system::windows_ocr_backend::allocations()
                },
                "Model must be reused"
            );
            crate::model_lifecycle::session_closed("native-ocr-probe-window");
            release(&config);
            assert!(!loaded(key));
            assert_eq!(crate::model_lifecycle::snapshot()[key], "unloaded");
            let ticket = crate::model_lifecycle::epoch(key);
            crate::model_lifecycle::loading(key, ticket).unwrap();
            crate::model_lifecycle::pin(key, ticket);
            warm(key, "en", ticket).unwrap();
            crate::model_lifecycle::finish(key, ticket, true);
            release(&serde_json::json!({"ocr_model_release_policy":"request"}));
            assert!(loaded(key), "Manual loads stay resident");
            crate::model_lifecycle::cancel(key);
            assert!(!loaded(key));
            println!("PASS: {engine} recognizes the fixture, reuses its engine, releases after the last window, and preserves manual loads");
        }
    }
}
