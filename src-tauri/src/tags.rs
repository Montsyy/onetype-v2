use std::fs;

use serde::Serialize;
use tauri::State;

use crate::error::AppResult;
use crate::library::{self, text};
use crate::links::code_mask;
use crate::storage::StorageState;
use crate::transfer::note_extension;

const MAX_FILE: u64 = 2 * 1024 * 1024;
const MAX_TAG: usize = 64;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NoteTags {
    pub path: String,
    pub tags: Vec<String>,
}

fn boundary(previous: Option<char>) -> bool {
    match previous {
        None => true,
        Some(ch) => ch.is_whitespace() || matches!(ch, '(' | '[' | ',' | ';' | '"' | '\''),
    }
}

fn tag_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '-' || ch == '/'
}

pub fn extract(text: &str) -> Vec<String> {
    let mask = code_mask(text);
    let mut tags: Vec<String> = Vec::new();
    let mut before: Option<char> = None;
    let mut previous: Option<char> = None;
    let mut line_start = true;
    for (index, ch) in text.char_indices() {
        let link_target = previous == Some('(') && before == Some(']');
        if ch == '#' && boundary(previous) && !link_target && !mask[index] {
            let rest = &text[index + 1..];
            let body: String = rest.chars().take_while(|c| tag_char(*c)).collect();
            let body = body.trim_end_matches(['/', '-']).to_string();
            let heading = line_start && rest.starts_with([' ', '#']);
            if !heading
                && !body.is_empty()
                && body.chars().count() <= MAX_TAG
                && body.chars().any(|c| !c.is_ascii_digit())
                && !body.starts_with('/')
            {
                let lower = body.to_lowercase();
                if !tags.contains(&lower) {
                    tags.push(lower);
                }
            }
        }
        line_start = ch == '\n' || (line_start && (ch == ' ' || ch == '\t' || ch == '>'));
        before = previous;
        previous = Some(ch);
    }
    tags
}

pub fn scan(root: &std::path::Path) -> Vec<NoteTags> {
    let mut result = Vec::new();
    library::walk_files(root, |path, rel| {
        if note_extension(rel) != Some("md") {
            return;
        }
        if fs::metadata(path)
            .map(|meta| meta.len() > MAX_FILE)
            .unwrap_or(true)
        {
            return;
        }
        let Ok(content) = fs::read_to_string(path) else {
            return;
        };
        let tags = extract(&content);
        if !tags.is_empty() {
            result.push(NoteTags {
                path: text(path),
                tags,
            });
        }
    });
    result
}

#[tauri::command]
pub async fn tags_scan(state: State<'_, StorageState>) -> AppResult<Vec<NoteTags>> {
    let root = library::root(&state)?;
    library::blocking(move || Ok(scan(&root))).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_tags() {
        let text = "# Judul\n## Sub\nCatatan #kuliah dan #Kuliah, (#proyek/onetype) #2026 #a-b-\nurl http://x.com/#bagian a#b\n`#kode`\n```\n#blok\n```\n> #kutipan\n#awal_baris";
        assert_eq!(
            extract(text),
            vec!["kuliah", "proyek/onetype", "a-b", "kutipan", "awal_baris"]
        );
    }

    #[test]
    fn ignores_heading_anchor_links() {
        let text = "Lihat [bagian](#bentuk-normal) dan ![gambar](#x) lalu (#proyek) [#label]";
        assert_eq!(extract(text), vec!["proyek", "label"]);
    }
}
