//! Enumerate font families once, on the settings command's background worker.
use std::sync::OnceLock;

pub fn installed() -> &'static [String] {
    static FAMILIES: OnceLock<Vec<String>> = OnceLock::new();
    FAMILIES.get_or_init(enumerate)
}

#[cfg(windows)]
fn enumerate() -> Vec<String> {
    use std::collections::BTreeSet;
    use windows::Win32::{
        Foundation::LPARAM,
        Graphics::Gdi::{
            EnumFontFamiliesExW, GetDC, ReleaseDC, DEFAULT_CHARSET, LOGFONTW, TEXTMETRICW,
        },
    };

    unsafe extern "system" fn collect(
        font: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        data: LPARAM,
    ) -> i32 {
        // GDI invokes this synchronously with the LOGFONT and set supplied below.
        let family = unsafe { &(*font).lfFaceName };
        let end = family.iter().position(|c| *c == 0).unwrap_or(family.len());
        let name = String::from_utf16_lossy(&family[..end]);
        if !name.is_empty() && !name.starts_with('@') && !name.chars().any(char::is_control) {
            unsafe { &mut *(data.0 as *mut BTreeSet<String>) }.insert(name);
        }
        1
    }

    let mut families = BTreeSet::new();
    unsafe {
        let dc = GetDC(None);
        if !dc.0.is_null() {
            let query = LOGFONTW {
                lfCharSet: DEFAULT_CHARSET,
                ..Default::default()
            };
            EnumFontFamiliesExW(
                dc,
                &query,
                Some(collect),
                LPARAM(&mut families as *mut BTreeSet<String> as isize),
                0,
            );
            ReleaseDC(None, dc);
        }
    }
    families.into_iter().collect()
}

#[cfg(not(windows))]
fn enumerate() -> Vec<String> {
    ["sans-serif", "serif", "monospace"]
        .map(String::from)
        .into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn font_catalog_is_cached_and_has_no_vertical_aliases() {
        let families = super::installed();
        assert!(!families.is_empty());
        assert!(families
            .iter()
            .all(|f| !f.starts_with('@') && !f.contains('\0')));
        assert_eq!(
            families.len(),
            families
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        );
        assert!(std::ptr::eq(families, super::installed()));
    }
}
