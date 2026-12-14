use std::collections::HashMap;
use std::sync::OnceLock;

use spellbook::Dictionary;

use crate::error::AppResult;
use crate::library;

const MAX_WORDS: usize = 4000;
const MAX_SUGGESTIONS: usize = 6;

static ENGLISH: OnceLock<Option<Dictionary>> = OnceLock::new();
static INDONESIAN: OnceLock<Option<Dictionary>> = OnceLock::new();

fn english() -> Option<&'static Dictionary> {
    ENGLISH
        .get_or_init(|| {
            Dictionary::new(
                include_str!("../dictionaries/en_US.aff"),
                include_str!("../dictionaries/en_US.dic"),
            )
            .ok()
        })
        .as_ref()
}

fn indonesian() -> Option<&'static Dictionary> {
    INDONESIAN
        .get_or_init(|| {
            Dictionary::new(
                include_str!("../dictionaries/id_ID.aff"),
                include_str!("../dictionaries/id_ID.dic"),
            )
            .ok()
        })
        .as_ref()
}

fn dictionaries(langs: &[String]) -> Vec<&'static Dictionary> {
    let mut list = Vec::new();
    if langs.iter().any(|lang| lang == "id") {
        list.extend(indonesian());
    }
    if langs.iter().any(|lang| lang == "en") {
        list.extend(english());
    }
    list
}

fn normalize(word: &str) -> String {
    word.replace(['\u{2019}', '\u{2018}'], "'")
}

fn known(dicts: &[&Dictionary], word: &str) -> bool {
    dicts.iter().any(|dict| dict.check(word))
}

pub fn correct(dicts: &[&Dictionary], word: &str) -> bool {
    let word = normalize(word);
    let word = word.trim_matches(|c: char| c == '\'' || c == '-');
    if word.is_empty() || dicts.is_empty() {
        return true;
    }
    if known(dicts, word) {
        return true;
    }
    if let Some(stem) = word.strip_suffix("'s") {
        if known(dicts, stem) {
            return true;
        }
    }
    if word.contains('-') {
        let parts: Vec<&str> = word.split('-').filter(|part| !part.is_empty()).collect();
        if !parts.is_empty() && parts.iter().all(|part| correct(dicts, part)) {
            return true;
        }
    }
    false
}

pub fn suggestions(dicts: &[&Dictionary], word: &str) -> Vec<String> {
    let word = normalize(word);
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut ranked: Vec<(usize, usize, String)> = Vec::new();
    for dict in dicts {
        let mut out = Vec::new();
        dict.suggest(&word, &mut out);
        for (rank, item) in out.into_iter().enumerate() {
            let key = item.to_lowercase();
            if seen.contains_key(&key) {
                continue;
            }
            seen.insert(key, ranked.len());
            ranked.push((rank, ranked.len(), item));
        }
    }
    ranked.sort_by_key(|(rank, order, _)| (*rank, *order));
    ranked
        .into_iter()
        .map(|(_, _, item)| item)
        .take(MAX_SUGGESTIONS)
        .collect()
}

#[tauri::command]
pub async fn spell_check(words: Vec<String>, langs: Vec<String>) -> AppResult<Vec<String>> {
    library::blocking(move || {
        let dicts = dictionaries(&langs);
        Ok(words
            .into_iter()
            .take(MAX_WORDS)
            .filter(|word| !correct(&dicts, word))
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn spell_suggest(word: String, langs: Vec<String>) -> AppResult<Vec<String>> {
    library::blocking(move || Ok(suggestions(&dictionaries(&langs), &word))).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn both() -> Vec<&'static Dictionary> {
        dictionaries(&["id".to_string(), "en".to_string()])
    }

    #[test]
    fn checks_indonesian_and_english() {
        let dicts = both();
        for word in [
            "rumah",
            "Pembelajaran",
            "anak-anak",
            "mengerjakan",
            "database",
            "consistent",
            "don't",
            "student's",
            "Normalisasi",
        ] {
            assert!(correct(&dicts, word), "{word}");
        }
        for word in ["rumha", "pembelajarn", "konsistenn", "databse"] {
            assert!(!correct(&dicts, word), "{word}");
        }
    }

    #[test]
    fn language_filter_applies() {
        let indonesian_only = dictionaries(&["id".to_string()]);
        assert!(correct(&indonesian_only, "rumah"));
        assert!(!correct(&indonesian_only, "because"));
        assert!(correct(&[], "apapunxyz"));
    }

    #[test]
    fn suggests_corrections() {
        let dicts = both();
        assert!(suggestions(&dicts, "rumha")
            .iter()
            .any(|item| item == "rumah"));
        assert!(suggestions(&dicts, "databse")
            .iter()
            .any(|item| item == "database"));
    }
}
