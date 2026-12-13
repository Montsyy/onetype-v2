use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn pick(id: &'static str, en: &'static str) -> &'static str {
    if english() {
        en
    } else {
        id
    }
}

fn is_english(locale: &str) -> bool {
    let lower = locale.trim().to_ascii_lowercase();
    lower == "en" || lower.starts_with("en-") || lower.starts_with("en_")
}

#[tauri::command]
pub fn app_set_locale(locale: String) {
    ENGLISH.store(is_english(&locale), Ordering::Relaxed);
}

macro_rules! tr {
    ($id:literal, $en:literal $(,)?) => {
        if $crate::i18n::english() {
            format!($en)
        } else {
            format!($id)
        }
    };
}

pub(crate) use tr;

#[cfg(test)]
mod tests {
    use super::is_english;

    #[test]
    fn recognizes_english_locales() {
        assert!(is_english("en"));
        assert!(is_english("EN-us"));
        assert!(is_english(" en_GB "));
        assert!(!is_english("id"));
        assert!(!is_english("id-ID"));
        assert!(!is_english("eng"));
        assert!(!is_english(""));
    }
}
