//! The languages that the user chose for Windows (SPEC-0030 §3.5).

use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::core::PWSTR;

/// `GetUserPreferredUILanguages`, most preferred first (`pt-BR`). A failure is
/// logged and gives an empty list, so English.
pub fn system_languages() -> Vec<String> {
    match read() {
        Ok(buffer) => split(&buffer),
        Err(e) => {
            log::error!("i18n: preferred languages unavailable: {e}");
            Vec::new()
        }
    }
}

/// The names, each ending in NUL, with one more NUL at the end.
fn read() -> windows::core::Result<Vec<u16>> {
    let (mut count, mut len) = (0u32, 0u32);
    // SAFETY: with no buffer and a zero length the call only writes the two
    // numbers, both valid for the call.
    unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut len) }?;
    let mut buffer = vec![0u16; len as usize];
    // SAFETY: `buffer` has room for the `len` UTF-16 units the call may write.
    unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut len,
        )
    }?;
    Ok(buffer)
}

fn split(buffer: &[u16]) -> Vec<String> {
    buffer
        .split(|&unit| unit == 0)
        .filter(|name| !name.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{split, system_languages};

    #[test]
    fn splits_at_each_nul() {
        let text = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        assert_eq!(split(&text("pt-BR\0en-US\0\0")), ["pt-BR", "en-US"]);
        assert!(split(&text("\0\0")).is_empty());
        assert!(split(&[]).is_empty());
    }

    /// AC-9: this computer has a language, as a name like `en-US`.
    #[test]
    fn this_computer_has_a_language() {
        let languages = system_languages();
        assert!(!languages.is_empty());
        for name in &languages {
            assert!(!name.is_empty() && !name.contains('_'), "{name}");
        }
    }
}
