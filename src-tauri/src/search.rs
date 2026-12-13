use std::fs;
use std::path::Path;

use serde::Serialize;
use tauri::State;

use crate::error::AppResult;
use crate::library::{self, text};
use crate::storage::StorageState;
use crate::transfer::conflict;
use crate::transfer::note_extension;

const MAX_FILE: u64 = 2 * 1024 * 1024;
const MAX_RESULTS: usize = 100;
const MAX_MATCHES: usize = 5;
const CONTEXT: usize = 48;
const MAX_QUERY: usize = 200;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LineMatch {
    pub line: usize,
    pub column: usize,
    pub before: String,
    pub matched: String,
    pub after: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub modified: u64,
    pub total: usize,
    pub matches: Vec<LineMatch>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub truncated: bool,
}

fn fold(line: &str, case_sensitive: bool) -> (String, Vec<usize>) {
    let mut folded = String::with_capacity(line.len());
    let mut owners = Vec::with_capacity(line.len());
    for (index, ch) in line.chars().enumerate() {
        if case_sensitive {
            folded.push(ch);
            owners.extend(std::iter::repeat(index).take(ch.len_utf8()));
        } else {
            for lower in ch.to_lowercase() {
                folded.push(lower);
                owners.extend(std::iter::repeat(index).take(lower.len_utf8()));
            }
        }
    }
    owners.push(line.chars().count());
    (folded, owners)
}

fn snippet(chars: &[char], start: usize, end: usize) -> (String, String, String) {
    let from = start.saturating_sub(CONTEXT);
    let to = (end + CONTEXT * 2).min(chars.len());
    let mut before: String = chars[from..start].iter().collect();
    let mut after: String = chars[end..to].iter().collect();
    if from > 0 {
        before = format!("…{}", before.trim_start());
    } else {
        before = before.trim_start().to_string();
    }
    if to < chars.len() {
        after.push('…');
    }
    (before, chars[start..end].iter().collect(), after)
}

pub fn find_in(content: &str, query: &str, case_sensitive: bool) -> (usize, Vec<LineMatch>) {
    let (needle, _) = fold(query, case_sensitive);
    if needle.is_empty() {
        return (0, Vec::new());
    }
    let mut total = 0;
    let mut matches = Vec::new();
    for (number, line) in content.lines().enumerate() {
        let (haystack, owners) = fold(line, case_sensitive);
        let mut offset = 0;
        let chars: Vec<char> = line.chars().collect();
        while let Some(found) = haystack[offset..].find(&needle) {
            let at = offset + found;
            let stop = at + needle.len();
            total += 1;
            if matches.len() < MAX_MATCHES {
                let start = owners[at];
                let end = owners[stop.min(owners.len() - 1)]
                    .max(start + 1)
                    .min(chars.len());
                let (before, matched, after) = snippet(&chars, start, end);
                matches.push(LineMatch {
                    line: number + 1,
                    column: start + 1,
                    before,
                    matched,
                    after,
                });
            }
            offset = stop;
        }
    }
    (total, matches)
}

pub fn search(root: &Path, query: &str, case_sensitive: bool) -> SearchResult {
    let query: String = query.trim().chars().take(MAX_QUERY).collect();
    let mut result = SearchResult::default();
    if query.chars().count() < 2 {
        return result;
    }
    library::walk_files(root, |path, rel| {
        if note_extension(rel).is_none() {
            return;
        }
        let Ok(meta) = fs::metadata(path) else {
            return;
        };
        if meta.len() > MAX_FILE {
            return;
        }
        let Ok(data) = fs::read(path) else {
            return;
        };
        let content = conflict::normalize(&data);
        let (total, matches) = find_in(&content, &query, case_sensitive);
        if total == 0 {
            return;
        }
        if result.hits.len() >= MAX_RESULTS {
            result.truncated = true;
            return;
        }
        let (folder, name) = rel.rsplit_once('/').unwrap_or(("", rel));
        result.hits.push(SearchHit {
            path: text(path),
            name: name.to_string(),
            folder: folder.to_string(),
            modified: library::modified_ms(&meta),
            total,
            matches,
        });
    });
    result
        .hits
        .sort_by(|a, b| b.total.cmp(&a.total).then(b.modified.cmp(&a.modified)));
    result
}

#[tauri::command]
pub async fn notes_search(
    state: State<'_, StorageState>,
    query: String,
    case_sensitive: Option<bool>,
) -> AppResult<SearchResult> {
    let root = library::root(&state)?;
    library::blocking(move || Ok(search(&root, &query, case_sensitive.unwrap_or(false)))).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::temp_root;

    #[test]
    fn finds_matches_with_context() {
        let (total, matches) = find_in("Halo dunia\nDUNIA kedua dunia", "dunia", false);
        assert_eq!(total, 3);
        assert_eq!(matches[0].line, 1);
        assert_eq!(matches[0].column, 6);
        assert_eq!(
            (matches[0].before.as_str(), matches[0].matched.as_str()),
            ("Halo ", "dunia")
        );
        assert_eq!(matches[1].matched, "DUNIA");
        assert_eq!(find_in("Dunia", "dunia", true).0, 0);
        let (_, unicode) = find_in("Ibu ÇOK senang, ẞtraße", "çok", false);
        assert_eq!(unicode[0].matched, "ÇOK");
        assert_eq!(find_in("ẞtraße", "ßtraße", false).1[0].matched, "ẞtraße");
        let long = format!("{}kata{}", "a".repeat(100), "b".repeat(200));
        let (_, cut) = find_in(&long, "kata", false);
        assert!(cut[0].before.starts_with('…') && cut[0].after.ends_with('…'));
    }

    #[test]
    fn searches_notes_only() {
        let root = temp_root("search");
        fs::create_dir_all(root.join("Kuliah")).unwrap();
        fs::create_dir_all(root.join(".onetype")).unwrap();
        fs::write(root.join("Kuliah/a.md"), "rapat besok\nrapat lagi").unwrap();
        fs::write(root.join("b.txt"), "Rapat").unwrap();
        fs::write(root.join("c.png"), "rapat").unwrap();
        fs::write(root.join(".onetype/x.md"), "rapat").unwrap();
        let result = search(&root, "rapat", false);
        let names: Vec<_> = result
            .hits
            .iter()
            .map(|h| (h.folder.as_str(), h.name.as_str(), h.total))
            .collect();
        assert_eq!(names, [("Kuliah", "a.md", 2), ("", "b.txt", 1)]);
        assert!(search(&root, "r", false).hits.is_empty());
        fs::remove_dir_all(root).ok();
    }
}
