//! Portable clipboard reads and origin tracking. Never store clipboard text on disk.
use sha2::{Digest, Sha256};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex,
};
use std::time::{Duration, Instant};
pub enum Content {
    Empty,
    Text(String),
    Image(crate::capture::Frame),
}
impl Content {
    pub fn fingerprint(&self) -> String {
        let mut h = Sha256::new();
        match self {
            Self::Empty => return String::new(),
            Self::Text(text) => {
                h.update(b"text:");
                h.update(text.as_bytes());
            }
            Self::Image(frame) => {
                h.update(b"rgba:");
                h.update(frame.width.to_le_bytes());
                h.update(frame.height.to_le_bytes());
                h.update(&frame.pixels);
            }
        }
        format!("{:x}", h.finalize())
    }
}
struct Mark {
    hash: String,
    sequence: Option<u32>,
    created: Instant,
}
static OWN: Mutex<Option<Mark>> = Mutex::new(None);
static INTERNAL: AtomicUsize = AtomicUsize::new(0);
pub fn sequence() -> Option<u32> {
    #[cfg(windows)]
    {
        Some(crate::system::clipboard_sequence())
    }
    #[cfg(not(windows))]
    {
        None
    }
}
pub fn mark_text(text: &str) {
    mark(Content::Text(text.into()).fingerprint());
}
fn mark(hash: String) {
    if let Ok(mut own) = OWN.lock() {
        *own = Some(Mark {
            hash,
            sequence: sequence(),
            created: Instant::now(),
        });
    }
}
fn is_own(mark: &Mark, hash: &str, sequence: Option<u32>) -> bool {
    mark.hash == hash
        && match sequence {
            Some(n) => mark.sequence == Some(n),
            None => mark.created.elapsed() < Duration::from_secs(3),
        }
}
pub fn busy() -> bool {
    INTERNAL.load(Ordering::Acquire) > 0
}
pub fn own(hash: &str, seq: Option<u32>) -> bool {
    INTERNAL.load(Ordering::Acquire) > 0
        || OWN
            .lock()
            .ok()
            .is_some_and(|own| own.as_ref().is_some_and(|m| is_own(m, hash, seq)))
}
pub struct InternalActivity;
pub fn internal_activity() -> InternalActivity {
    INTERNAL.fetch_add(1, Ordering::AcqRel);
    InternalActivity
}
impl Drop for InternalActivity {
    fn drop(&mut self) {
        if let Ok(value) = read() {
            mark(value.fingerprint());
        }
        INTERNAL.fetch_sub(1, Ordering::AcqRel);
    }
}
pub fn read() -> Result<Content, String> {
    crate::system::with_clipboard(|c| {
        match c.get_image() {
            Ok(image) => {
                if image.width == 0
                    || image.height == 0
                    || image.bytes.len()
                        != image.width.saturating_mul(image.height).saturating_mul(4)
                    || image.width > 16384
                    || image.height > 16384
                    || image.width.saturating_mul(image.height) > 32_000_000
                {
                    return Err(arboard::Error::ContentNotAvailable);
                }
                return Ok(Content::Image(crate::capture::Frame {
                    x: 0,
                    y: 0,
                    width: image.width as u32,
                    height: image.height as u32,
                    pixels: image.bytes.into_owned(),
                }));
            }
            Err(arboard::Error::ClipboardOccupied) => {
                return Err(arboard::Error::ClipboardOccupied)
            }
            Err(_) => {}
        }
        match c.get_text() {
            Ok(text) if !text.trim().is_empty() => Ok(Content::Text(text)),
            Err(arboard::Error::ClipboardOccupied) => Err(arboard::Error::ClipboardOccupied),
            _ => Ok(Content::Empty),
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_writes_do_not_hide_later_external_copies() {
        let m = Mark {
            hash: "same".into(),
            sequence: Some(10),
            created: Instant::now(),
        };
        assert!(is_own(&m, "same", Some(10)));
        assert!(!is_own(&m, "same", Some(11)));
        assert!(!is_own(&m, "other", Some(10)));
    }
    #[test]
    fn text_and_image_hashes_have_separate_domains() {
        let text = Content::Text("abc".into());
        let image = Content::Image(crate::capture::Frame {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
            pixels: vec![1, 2, 3, 255],
        });
        assert_ne!(text.fingerprint(), image.fingerprint());
    }
}
