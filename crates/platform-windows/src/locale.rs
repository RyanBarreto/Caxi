//! The display language of Windows, read with local Win32 calls only: no
//! elevation, no network, nothing stored.

use caxi_core::Language;

/// Chooses a language from what Windows reported: the user's preferred UI
/// languages (best first) and, if that list could not be read, the locale name
/// of the default UI language. `None` when neither names a supported one.
pub fn choose(preferred: Option<&[String]>, fallback: Option<&str>) -> Option<Language> {
    match preferred {
        Some(list) if !list.is_empty() => Language::from_preferences(list),
        _ => fallback.and_then(Language::from_tag),
    }
}

/// Splits the double-null-terminated list returned by Windows.
pub fn split_multi_sz(buffer: &[u16]) -> Vec<String> {
    buffer
        .split(|&c| c == 0)
        .take_while(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

/// The language Windows shows its interface in. Never fails: a Win32 error
/// only means `None`.
#[cfg(windows)]
pub fn detect() -> Option<Language> {
    let preferred = preferred_ui_languages();
    let fallback = default_ui_language();
    choose(preferred.as_deref(), fallback.as_deref())
}

#[cfg(windows)]
fn preferred_ui_languages() -> Option<Vec<String>> {
    use windows::core::PWSTR;
    use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

    let (mut count, mut len) = (0u32, 0u32);
    // First call: ask for the size.
    unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, PWSTR::null(), &mut len).ok()?;
    }
    let mut buffer = vec![0u16; len as usize];
    unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
        .ok()?;
    }
    Some(split_multi_sz(&buffer))
}

#[cfg(windows)]
fn default_ui_language() -> Option<String> {
    use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};

    let id = unsafe { GetUserDefaultUILanguage() };
    let mut name = [0u16; 85]; // LOCALE_NAME_MAX_LENGTH
    let len = unsafe { LCIDToLocaleName(u32::from(id), Some(&mut name), 0) };
    (len > 1).then(|| String::from_utf16_lossy(&name[..len as usize - 1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn prefers_the_user_list() {
        let l = list(&["es-MX", "en-US"]);
        assert_eq!(choose(Some(&l), Some("pt-BR")), Some(Language::ES));
    }

    #[test]
    fn uses_the_default_language_when_the_list_fails() {
        assert_eq!(choose(None, Some("pt-PT")), Some(Language::PT_BR));
        assert_eq!(choose(Some(&[]), Some("en-GB")), Some(Language::EN_US));
    }

    #[test]
    fn total_failure_and_unsupported_languages_give_nothing() {
        assert_eq!(choose(None, None), None);
        assert_eq!(choose(Some(&list(&["ja-JP"])), Some("ja-JP")), None);
    }

    #[test]
    fn reads_the_windows_string_list() {
        let raw: Vec<u16> = "pt-BR\0en-US\0\0junk".encode_utf16().collect();
        assert_eq!(split_multi_sz(&raw), list(&["pt-BR", "en-US"]));
        assert!(split_multi_sz(&[0, 0]).is_empty());
    }
}
