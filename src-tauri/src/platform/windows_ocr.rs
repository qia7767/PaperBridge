use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Mutex,
    },
    thread,
};
use windows::{core::HSTRING, Globalization::Language, Media::Ocr::OcrEngine};
thread_local! { static ENGINES: std::cell::RefCell<HashMap<String,OcrEngine>> = std::cell::RefCell::new(HashMap::new()); }
static LOADED: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
static ALLOCATIONS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
pub fn allocations() -> usize {
    ALLOCATIONS.load(Ordering::Relaxed)
}
enum Job {
    Recognize(PathBuf, String, mpsc::Sender<Result<Value, String>>),
    Warm(String, mpsc::Sender<Result<Value, String>>),
    Stop,
}
struct Worker {
    tx: mpsc::Sender<Job>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.tx.send(Job::Stop);
        if let Some(worker) = self.thread.take() {
            let _ = worker.join();
        }
    }
}
static WORKER: Mutex<Option<Worker>> = Mutex::new(None);
fn cached_engine(language: &str) -> Result<OcrEngine, String> {
    ENGINES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(engine) = cache.get(language) {
            return Ok(engine.clone());
        }
        let available = crate::system::windows_languages();
        let tag = available
            .iter()
            .find(|tag| crate::windows_packages::tag_matches(language, tag))
            .cloned()
            .unwrap_or_else(|| {
                crate::windows_packages::language_tag(language)
                    .unwrap_or(language)
                    .to_owned()
            });
        let lang =
            Language::CreateLanguage(&HSTRING::from(tag.as_str())).map_err(|e| e.to_string())?;
        let engine = OcrEngine::TryCreateFromLanguage(&lang)
            .map_err(|_| "Windows OCR 尚未安装所选语言包")?;
        #[cfg(test)]
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        if cache.len() >= 4 {
            cache.clear();
        }
        cache.insert(language.into(), engine.clone());
        LOADED.store(true, Ordering::Release);
        Ok(engine)
    })
}
fn request(path: Option<&Path>, language: &str) -> Result<Value, String> {
    let mut slot = WORKER.lock().map_err(|_| "模型状态锁定")?;
    if slot.is_none() {
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let initialized = unsafe {
                windows::Win32::System::WinRT::RoInitialize(
                    windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
                )
            }
            .is_ok();
            while let Ok(job) = rx.recv() {
                match job {
                    Job::Recognize(path, language, reply) => {
                        let _ = reply.send(recognize_inner(&path, &language));
                    }
                    Job::Warm(language, reply) => {
                        let _ = reply.send(cached_engine(&language).map(|_| json!({"ok":true})));
                    }
                    Job::Stop => break,
                }
            }
            ENGINES.with(|cache| cache.borrow_mut().clear());
            LOADED.store(false, Ordering::Release);
            if initialized {
                unsafe { windows::Win32::System::WinRT::RoUninitialize() }
            }
        });
        *slot = Some(Worker {
            tx,
            thread: Some(worker),
        });
    }
    let (tx, rx) = mpsc::channel();
    let job = match path {
        Some(path) => Job::Recognize(path.to_owned(), language.into(), tx),
        None => Job::Warm(language.into(), tx),
    };
    slot.as_ref()
        .unwrap()
        .tx
        .send(job)
        .map_err(|_| "模型进程已退出，请重试")?;
    rx.recv().map_err(|_| "模型进程已退出，请重试")?
}
pub fn recognize(path: &Path, language: &str) -> Result<Value, String> {
    request(Some(path), language)
}
pub fn warm(language: &str) -> Result<(), String> {
    request(None, language).map(|_| ())
}
pub fn loaded() -> bool {
    LOADED.load(Ordering::Acquire)
}
pub fn unload() {
    if let Ok(mut slot) = WORKER.lock() {
        slot.take();
    }
}
pub fn release(config: &Value) {
    if let Ok(mut slot) = WORKER.try_lock() {
        if crate::model_lifecycle::claim_automatic_release("windowsocr", config) {
            slot.take();
        }
    }
}
fn recognize_inner(path: &std::path::Path, language: &str) -> Result<Value, String> {
    use windows::{
        Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap},
        Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
    };
    struct Apartment(bool);
    impl Drop for Apartment {
        fn drop(&mut self) {
            if self.0 {
                unsafe { windows::Win32::System::WinRT::RoUninitialize() }
            }
        }
    }
    let _apartment = Apartment(
        unsafe {
            windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
            )
        }
        .is_ok(),
    );
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let stream = InMemoryRandomAccessStream::new().map_err(|e| e.to_string())?;
    let output = stream.GetOutputStreamAt(0).map_err(|e| e.to_string())?;
    let writer = DataWriter::CreateDataWriter(&output).map_err(|e| e.to_string())?;
    writer.WriteBytes(&bytes).map_err(|e| e.to_string())?;
    writer
        .StoreAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    writer.DetachStream().map_err(|e| e.to_string())?;
    stream.Seek(0).map_err(|e| e.to_string())?;
    let decoder = BitmapDecoder::CreateAsync(&stream)
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let bitmap = decoder
        .GetSoftwareBitmapAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let bitmap = SoftwareBitmap::ConvertWithAlpha(
        &bitmap,
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Ignore,
    )
    .map_err(|e| e.to_string())?;
    let engine = cached_engine(language)?;
    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    for line in result.Lines().map_err(|e| e.to_string())? {
        let mut l = f64::MAX;
        let mut t = f64::MAX;
        let mut right = 0f64;
        let mut bottom = 0f64;
        for word in line.Words().map_err(|e| e.to_string())? {
            let r = word.BoundingRect().map_err(|e| e.to_string())?;
            l = l.min(r.X as f64);
            t = t.min(r.Y as f64);
            right = right.max((r.X + r.Width) as f64);
            bottom = bottom.max((r.Y + r.Height) as f64)
        }
        let text = line.Text().map_err(|e| e.to_string())?.to_string();
        if l.is_finite() {
            items.push(json!({"text":text,"box":[[l,t],[right,t],[right,bottom],[l,bottom]],"confidence":1.0}))
        }
    }
    Ok(json!({"text":result.Text().map_err(|e|e.to_string())?.to_string(),"items":items}))
}
