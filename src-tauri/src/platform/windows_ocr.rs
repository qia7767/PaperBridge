use serde_json::{json, Value};
pub fn recognize(path: &std::path::Path, language: &str) -> Result<Value, String> {
    use windows::{
        core::HSTRING,
        Globalization::Language,
        Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap},
        Media::Ocr::OcrEngine,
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
    let lang = Language::CreateLanguage(&HSTRING::from(tag.as_str())).map_err(|e| e.to_string())?;
    let engine =
        OcrEngine::TryCreateFromLanguage(&lang).map_err(|_| "Windows OCR 尚未安装所选语言包")?;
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
