use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::AppResult;
use crate::history;
use crate::library;
use crate::storage::StorageState;
use crate::transfer::note_extension;

const MAX_FILE: u64 = 2 * 1024 * 1024;

#[derive(Debug, Deserialize)]
pub struct LinkChange {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LinkUpdate {
    pub links: usize,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wikilink {
    pub start: usize,
    pub end: usize,
    pub target: String,
    pub rest: String,
}

fn stem(rel: &str) -> &str {
    match note_extension(rel) {
        Some(_) => rel.rsplit_once('.').map(|(base, _)| base).unwrap_or(rel),
        None => rel,
    }
}

fn base_name(rel: &str) -> &str {
    let stem = stem(rel);
    stem.rsplit_once('/').map(|(_, name)| name).unwrap_or(stem)
}

fn folder_of(rel: &str) -> &str {
    rel.rsplit_once('/').map(|(folder, _)| folder).unwrap_or("")
}

fn depth(rel: &str) -> usize {
    rel.matches('/').count()
}

fn is_md(rel: &str) -> bool {
    note_extension(rel) == Some("md")
}

pub fn resolve<'a>(target: &str, from_folder: &str, notes: &'a [String]) -> Option<&'a String> {
    let mut wanted = target
        .trim()
        .trim_start_matches("./")
        .trim_start_matches('/')
        .to_string();
    let ext = note_extension(&wanted).map(str::to_string);
    if ext.is_some() {
        wanted = stem(&wanted).to_string();
    }
    let wanted = wanted.to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    let ext_ok = |rel: &String| {
        ext.as_deref()
            .map_or(true, |ext| note_extension(rel) == Some(ext))
    };
    let pick = |candidates: Vec<&'a String>| -> Option<&'a String> {
        let filtered: Vec<&'a String> = candidates
            .iter()
            .copied()
            .filter(|rel| ext_ok(rel))
            .collect();
        let pool = if filtered.is_empty() {
            candidates
        } else {
            filtered
        };
        pool.into_iter().min_by(|a, b| {
            let rank = |rel: &str| {
                (
                    folder_of(rel) != from_folder,
                    !is_md(rel),
                    depth(rel),
                    rel.to_lowercase(),
                )
            };
            rank(a).cmp(&rank(b))
        })
    };
    if wanted.contains('/') {
        let exact: Vec<&String> = notes
            .iter()
            .filter(|rel| stem(rel).to_lowercase() == wanted)
            .collect();
        if !exact.is_empty() {
            return pick(exact);
        }
        if from_folder.is_empty() {
            return None;
        }
        let local = format!("{}/{}", from_folder.to_lowercase(), wanted);
        let near: Vec<&String> = notes
            .iter()
            .filter(|rel| stem(rel).to_lowercase() == local)
            .collect();
        return pick(near);
    }
    pick(
        notes
            .iter()
            .filter(|rel| base_name(rel).to_lowercase() == wanted)
            .collect(),
    )
}

pub fn code_mask(text: &str) -> Vec<bool> {
    let mut mask = vec![false; text.len()];
    let mut fence: Option<(char, usize)> = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start_matches([' ', '\t']);
        let indent = line.len() - trimmed.len();
        let marker = trimmed.chars().next().filter(|ch| *ch == '`' || *ch == '~');
        let run = marker
            .map(|ch| trimmed.chars().take_while(|c| *c == ch).count())
            .unwrap_or(0);
        if let Some((ch, size)) = fence {
            mask[offset..offset + line.len()].fill(true);
            if indent < 4 && marker == Some(ch) && run >= size && trimmed[run..].trim().is_empty() {
                fence = None;
            }
        } else if indent < 4 && run >= 3 {
            fence = marker.map(|ch| (ch, run));
            mask[offset..offset + line.len()].fill(true);
        } else {
            let bytes = line.as_bytes();
            let mut index = 0;
            while index < bytes.len() {
                if bytes[index] != b'`' {
                    index += 1;
                    continue;
                }
                let open = index;
                while index < bytes.len() && bytes[index] == b'`' {
                    index += 1;
                }
                let size = index - open;
                let mut probe = index;
                let mut close = None;
                while probe < bytes.len() {
                    if bytes[probe] == b'`' {
                        let from = probe;
                        while probe < bytes.len() && bytes[probe] == b'`' {
                            probe += 1;
                        }
                        if probe - from == size {
                            close = Some(probe);
                            break;
                        }
                    } else {
                        probe += 1;
                    }
                }
                if let Some(close) = close {
                    mask[offset + open..offset + close].fill(true);
                    index = close;
                }
            }
        }
        offset += line.len();
    }
    mask
}

pub fn find_links(text: &str) -> Vec<Wikilink> {
    let mask = code_mask(text);
    let mut links = Vec::new();
    let mut search = 0;
    while let Some(found) = text[search..].find("[[") {
        let start = search + found;
        search = start + 2;
        if mask[start] {
            continue;
        }
        let Some(close) = text[start + 2..].find("]]") else {
            break;
        };
        let inner = &text[start + 2..start + 2 + close];
        if inner.contains(['[', ']', '\n']) {
            continue;
        }
        let (target, rest) = match inner.find(['#', '|']) {
            Some(cut) => (&inner[..cut], &inner[cut..]),
            None => (inner, ""),
        };
        if target.trim().is_empty() {
            continue;
        }
        let end = start + 2 + close + 2;
        links.push(Wikilink {
            start,
            end,
            target: target.to_string(),
            rest: rest.to_string(),
        });
        search = end;
    }
    links
}

pub fn link_text(target_rel: &str, from_folder: &str, notes: &[String], keep_ext: bool) -> String {
    let name = base_name(target_rel);
    let short = if resolve(name, from_folder, notes).map(String::as_str) == Some(target_rel) {
        name.to_string()
    } else {
        stem(target_rel).to_string()
    };
    if keep_ext {
        match note_extension(target_rel) {
            Some(ext) => format!("{short}.{ext}"),
            None => short,
        }
    } else {
        short
    }
}

fn relative(root: &Path, raw: &str) -> Option<String> {
    let path = PathBuf::from(raw);
    if let Ok(rel) = path.strip_prefix(root) {
        return Some(library::rel_string(rel));
    }
    let canonical_root = fs::canonicalize(root).ok()?;
    if let Ok(rel) = path.strip_prefix(&canonical_root) {
        return Some(library::rel_string(rel));
    }
    let parent = fs::canonicalize(path.parent()?).ok()?;
    let full = parent.join(path.file_name()?);
    full.strip_prefix(&canonical_root)
        .ok()
        .map(library::rel_string)
}

fn map_back(rel: &str, moves: &[(String, String)]) -> String {
    for (from, to) in moves {
        if rel == to {
            return from.clone();
        }
        if let Some(rest) = rel
            .strip_prefix(to.as_str())
            .and_then(|rest| rest.strip_prefix('/'))
        {
            return format!("{from}/{rest}");
        }
    }
    rel.to_string()
}

pub fn rewrite(
    text: &str,
    own_old: &str,
    own_new: &str,
    old_notes: &[String],
    new_notes: &[String],
    moved: &HashMap<String, String>,
) -> Option<(String, usize)> {
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    let mut count = 0;
    for link in find_links(text) {
        let Some(old_target) = resolve(&link.target, folder_of(own_old), old_notes) else {
            continue;
        };
        let Some(new_target) = moved.get(old_target) else {
            continue;
        };
        let trimmed = link.target.trim();
        let keep_ext = note_extension(trimmed).is_some();
        let mut replacement = link_text(new_target, folder_of(own_new), new_notes, keep_ext);
        if trimmed.contains('/') && !replacement.contains('/') {
            let full = stem(new_target).to_string();
            replacement = if keep_ext {
                format!("{full}.{}", note_extension(new_target).unwrap_or("md"))
            } else {
                full
            };
        }
        if replacement == trimmed {
            continue;
        }
        output.push_str(&text[cursor..link.start]);
        output.push_str("[[");
        output.push_str(&replacement);
        output.push_str(&link.rest);
        output.push_str("]]");
        cursor = link.end;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    output.push_str(&text[cursor..]);
    Some((output, count))
}

pub fn update(root: &Path, changes: &[LinkChange], skip: Option<&str>) -> AppResult<LinkUpdate> {
    let moves: Vec<(String, String)> = changes
        .iter()
        .filter_map(|change| Some((relative(root, &change.from)?, relative(root, &change.to)?)))
        .filter(|(from, to)| from != to && !from.is_empty() && !to.is_empty())
        .collect();
    let mut result = LinkUpdate::default();
    if moves.is_empty() {
        return Ok(result);
    }
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    library::walk_files(root, |path, rel| {
        if note_extension(rel).is_some() {
            files.push((path.to_path_buf(), rel.to_string()));
        }
    });
    let new_notes: Vec<String> = files.iter().map(|(_, rel)| rel.clone()).collect();
    let old_notes: Vec<String> = new_notes.iter().map(|rel| map_back(rel, &moves)).collect();
    let moved: HashMap<String, String> = old_notes
        .iter()
        .zip(&new_notes)
        .filter(|(old, new)| old != new)
        .map(|(old, new)| (old.clone(), new.clone()))
        .collect();
    if moved.is_empty() {
        return Ok(result);
    }
    let skip = skip.map(PathBuf::from);
    for ((path, rel), old_rel) in files.iter().zip(&old_notes) {
        if !is_md(rel) || skip.as_deref() == Some(path.as_path()) {
            continue;
        }
        if fs::metadata(path)
            .map(|meta| meta.len() > MAX_FILE)
            .unwrap_or(true)
        {
            continue;
        }
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        let Some((updated, count)) = rewrite(&text, old_rel, rel, &old_notes, &new_notes, &moved)
        else {
            continue;
        };
        history::capture(root, path);
        library::write_atomic(path, updated.as_bytes())?;
        result.links += count;
        result.files.push(path.to_string_lossy().into_owned());
    }
    Ok(result)
}

#[tauri::command]
pub async fn links_update(
    state: State<'_, StorageState>,
    changes: Vec<LinkChange>,
    skip: Option<String>,
) -> AppResult<LinkUpdate> {
    let root = library::root(&state)?;
    library::blocking(move || update(&root, &changes, skip.as_deref())).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::temp_root;

    fn notes(list: &[&str]) -> Vec<String> {
        list.iter().map(|rel| rel.to_string()).collect()
    }

    #[test]
    fn finds_links_outside_code() {
        let text = "Lihat [[Rapat]] dan [[Kerja/Ide#Bagian|ide]].\n`[[bukan]]`\n```\n[[juga bukan]]\n```\n[[ ]] [[a]]";
        let links = find_links(text);
        let targets: Vec<&str> = links.iter().map(|link| link.target.as_str()).collect();
        assert_eq!(targets, vec!["Rapat", "Kerja/Ide", "a"]);
        assert_eq!(links[1].rest, "#Bagian|ide");
        assert_eq!(&text[links[0].start..links[0].end], "[[Rapat]]");
    }

    #[test]
    fn resolves_by_folder_then_depth() {
        let list = notes(&[
            "Rapat.md",
            "Kerja/Rapat.md",
            "Kerja/Arsip/Rapat.txt",
            "Kerja/Ide.md",
            "Lain/Ide.md",
        ]);
        assert_eq!(resolve("Rapat", "", &list).unwrap(), "Rapat.md");
        assert_eq!(resolve("rapat", "Kerja", &list).unwrap(), "Kerja/Rapat.md");
        assert_eq!(
            resolve("Rapat.txt", "", &list).unwrap(),
            "Kerja/Arsip/Rapat.txt"
        );
        assert_eq!(resolve("Ide", "Lain", &list).unwrap(), "Lain/Ide.md");
        assert_eq!(resolve("Ide", "", &list).unwrap(), "Kerja/Ide.md");
        assert_eq!(resolve("Kerja/Ide", "", &list).unwrap(), "Kerja/Ide.md");
        assert_eq!(
            resolve("Arsip/Rapat", "Kerja", &list).unwrap(),
            "Kerja/Arsip/Rapat.txt"
        );
        assert!(resolve("Tidak ada", "", &list).is_none());
        assert_eq!(link_text("Kerja/Rapat.md", "", &list, false), "Kerja/Rapat");
        assert_eq!(link_text("Kerja/Ide.md", "", &list, false), "Ide");
    }

    #[test]
    fn rewrites_links_after_rename_and_move() {
        let root = temp_root("links-update");
        fs::create_dir_all(root.join("Kerja")).unwrap();
        fs::write(
            root.join("Indeks.md"),
            "Lihat [[Rapat|rapat besar]] dan [[Rapat#Agenda]].\n`[[Rapat]]`\n[[Lain]]\n",
        )
        .unwrap();
        fs::write(
            root.join("Kerja/Catatan.md"),
            "Ke [[Rapat.md]] lalu [[Indeks]].\r\n",
        )
        .unwrap();
        fs::write(root.join("Lain.md"), "tanpa tautan").unwrap();
        fs::write(root.join("Teks.txt"), "[[Rapat]]").unwrap();
        fs::write(root.join("Pertemuan.md"), "isi").unwrap();
        let change = LinkChange {
            from: root.join("Rapat.md").to_string_lossy().into_owned(),
            to: root.join("Pertemuan.md").to_string_lossy().into_owned(),
        };
        let result = update(&root, &[change], None).unwrap();
        assert_eq!(result.links, 3);
        assert_eq!(result.files.len(), 2);
        assert_eq!(
            fs::read_to_string(root.join("Indeks.md")).unwrap(),
            "Lihat [[Pertemuan|rapat besar]] dan [[Pertemuan#Agenda]].\n`[[Rapat]]`\n[[Lain]]\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("Kerja/Catatan.md")).unwrap(),
            "Ke [[Pertemuan.md]] lalu [[Indeks]].\r\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("Teks.txt")).unwrap(),
            "[[Rapat]]"
        );

        fs::create_dir_all(root.join("Arsip")).unwrap();
        fs::write(root.join("Arsip/Pertemuan.md"), "lama").unwrap();
        fs::rename(root.join("Kerja"), root.join("Pindahan")).unwrap();
        fs::write(root.join("Indeks.md"), "[[Kerja/Catatan]] dan [[Catatan]]").unwrap();
        let change = LinkChange {
            from: root.join("Kerja").to_string_lossy().into_owned(),
            to: root.join("Pindahan").to_string_lossy().into_owned(),
        };
        let result = update(&root, &[change], None).unwrap();
        assert_eq!(result.links, 1);
        assert_eq!(
            fs::read_to_string(root.join("Indeks.md")).unwrap(),
            "[[Pindahan/Catatan]] dan [[Catatan]]"
        );
        let skip = root.join("Indeks.md").to_string_lossy().into_owned();
        fs::write(root.join("Indeks.md"), "[[Catatan]]").unwrap();
        fs::rename(
            root.join("Pindahan/Catatan.md"),
            root.join("Pindahan/Baru.md"),
        )
        .unwrap();
        let change = LinkChange {
            from: root
                .join("Pindahan/Catatan.md")
                .to_string_lossy()
                .into_owned(),
            to: root.join("Pindahan/Baru.md").to_string_lossy().into_owned(),
        };
        let result = update(&root, &[change], Some(&skip)).unwrap();
        assert_eq!(result.links, 0);
        let _ = fs::remove_dir_all(&root);
    }
}
