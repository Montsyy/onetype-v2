use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::AppResult;
use crate::library::{self, invalid, meta_dir, now_ms};
use crate::storage::StorageState;
use crate::transfer::conflict::{self, Changes};
use crate::transfer::note_extension;

const WINDOW_MS: u64 = 10 * 60 * 1000;
const KEEP_MS: u64 = 30 * 24 * 60 * 60 * 1000;
const MAX_VERSIONS: usize = 50;
const MIN_KEEP: usize = 5;
const MAX_SNAPSHOT: u64 = 5 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
struct Meta {
    rel: String,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub id: u64,
    pub size: u64,
}

fn key(rel: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in rel.to_lowercase().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn history_root(root: &Path) -> PathBuf {
    meta_dir(root, "history")
}

fn dir_for(root: &Path, rel: &str) -> PathBuf {
    history_root(root).join(key(rel))
}

fn versions_in(dir: &Path) -> Vec<Version> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut list: Vec<Version> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let id = name.strip_suffix(".txt")?.parse().ok()?;
            let size = entry.metadata().ok()?.len();
            Some(Version { id, size })
        })
        .collect();
    list.sort_by_key(|version| std::cmp::Reverse(version.id));
    list
}

fn prune(dir: &Path, now: u64) {
    for (index, version) in versions_in(dir).iter().enumerate() {
        let expired = index >= MIN_KEEP && now.saturating_sub(version.id) > KEEP_MS;
        if index >= MAX_VERSIONS || expired {
            let _ = fs::remove_file(dir.join(format!("{}.txt", version.id)));
        }
    }
}

fn note_rel(root: &Path, path: &str) -> Option<(PathBuf, String, PathBuf)> {
    let located = library::locate_note(root, path)?;
    note_extension(&located.rel)?;
    Some((located.root, located.rel, located.path))
}

pub fn capture_at(root: &Path, path: &str, now: u64, force: bool) -> AppResult<bool> {
    let Some((root, rel, file)) = note_rel(root, path) else {
        return Ok(false);
    };
    let size = fs::metadata(&file)?.len();
    if size == 0 || size > MAX_SNAPSHOT {
        return Ok(false);
    }
    let dir = dir_for(&root, &rel);
    let versions = versions_in(&dir);
    if let Some(latest) = versions.first() {
        if !force && now.saturating_sub(latest.id) < WINDOW_MS {
            return Ok(false);
        }
    }
    let data = fs::read(&file)?;
    if let Some(latest) = versions.first() {
        if let Ok(previous) = fs::read(dir.join(format!("{}.txt", latest.id))) {
            if conflict::same_content(&previous, &data) {
                return Ok(false);
            }
        }
    }
    fs::create_dir_all(&dir)?;
    let meta = serde_json::to_vec(&Meta { rel }).unwrap_or_default();
    library::write_atomic(&dir.join("meta.json"), &meta)?;
    let id = versions
        .first()
        .map_or(now, |latest| now.max(latest.id + 1));
    fs::write(dir.join(format!("{id}.txt")), &data)?;
    prune(&dir, now);
    Ok(true)
}

pub fn capture(root: &Path, path: &Path) {
    let _ = capture_at(root, &path.to_string_lossy(), now_ms(), true);
}

pub fn list(root: &Path, path: &str) -> Vec<Version> {
    match note_rel(root, path) {
        Some((root, rel, _)) => versions_in(&dir_for(&root, &rel)),
        None => Vec::new(),
    }
}

pub fn read(root: &Path, path: &str, id: u64) -> AppResult<String> {
    let (root, rel, _) = note_rel(root, path)
        .ok_or_else(|| invalid("Catatan tidak ditemukan.", "The note was not found."))?;
    let data = fs::read(dir_for(&root, &rel).join(format!("{id}.txt"))).map_err(|_| {
        invalid(
            "Versi ini sudah tidak tersedia.",
            "This version is no longer available.",
        )
    })?;
    Ok(conflict::normalize(&data))
}

pub fn rename(root: &Path, from_rel: &str, to_rel: &str) {
    let base = history_root(root);
    let Ok(entries) = fs::read_dir(&base) else {
        return;
    };
    for entry in entries.flatten() {
        let meta_path = entry.path().join("meta.json");
        let Some(meta) = fs::read(&meta_path)
            .ok()
            .and_then(|data| serde_json::from_slice::<Meta>(&data).ok())
        else {
            continue;
        };
        let next = if meta.rel == from_rel {
            to_rel.to_string()
        } else if let Some(rest) = meta.rel.strip_prefix(&format!("{from_rel}/")) {
            format!("{to_rel}/{rest}")
        } else {
            continue;
        };
        let target = dir_for(root, &next);
        if target.exists() {
            for version in versions_in(&entry.path()) {
                let name = format!("{}.txt", version.id);
                let _ = fs::rename(entry.path().join(&name), target.join(&name));
            }
            let _ = fs::remove_dir_all(entry.path());
            prune(&target, now_ms());
        } else if fs::rename(entry.path(), &target).is_err() {
            continue;
        }
        let data = serde_json::to_vec(&Meta { rel: next }).unwrap_or_default();
        let _ = fs::write(target.join("meta.json"), data);
    }
}

fn rel_of(root: &Path, path: &str) -> Option<(PathBuf, String)> {
    let canonical_root = fs::canonicalize(root).ok()?;
    let path = PathBuf::from(path);
    let parent = fs::canonicalize(path.parent()?).ok()?;
    let rel = parent.join(path.file_name()?);
    let rel = rel.strip_prefix(&canonical_root).ok()?;
    Some((canonical_root, library::rel_string(rel)))
}

#[derive(Debug, Deserialize)]
pub struct PathChange {
    pub from: String,
    pub to: String,
}

#[tauri::command]
pub async fn history_capture(
    state: State<'_, StorageState>,
    path: String,
    force: Option<bool>,
) -> AppResult<bool> {
    let root = library::root(&state)?;
    library::blocking(move || capture_at(&root, &path, now_ms(), force.unwrap_or(false))).await
}

#[tauri::command]
pub async fn history_list(state: State<'_, StorageState>, path: String) -> AppResult<Vec<Version>> {
    let root = library::root(&state)?;
    library::blocking(move || Ok(list(&root, &path))).await
}

#[tauri::command]
pub async fn history_read(
    state: State<'_, StorageState>,
    path: String,
    id: u64,
) -> AppResult<String> {
    let root = library::root(&state)?;
    library::blocking(move || read(&root, &path, id)).await
}

#[tauri::command]
pub async fn history_compare(
    state: State<'_, StorageState>,
    path: String,
    id: u64,
    current: String,
) -> AppResult<Changes> {
    let root = library::root(&state)?;
    library::blocking(move || {
        let old = read(&root, &path, id)?;
        Ok(conflict::compare(
            &old,
            &conflict::normalize(current.as_bytes()),
        ))
    })
    .await
}

#[tauri::command]
pub async fn history_rename(
    state: State<'_, StorageState>,
    changes: Vec<PathChange>,
) -> AppResult<()> {
    let root = library::root(&state)?;
    library::blocking(move || {
        for change in changes {
            let (Some((base, from)), Some((_, to))) =
                (rel_of(&root, &change.from), rel_of(&root, &change.to))
            else {
                continue;
            };
            if from != to && !from.is_empty() && !to.is_empty() {
                rename(&base, &from, &to);
            }
        }
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{temp_root, text};

    #[test]
    fn captures_once_per_window() {
        let root = temp_root("history");
        let note = root.join("a.md");
        fs::write(&note, "satu").unwrap();
        let path = text(&note);
        assert!(capture_at(&root, &path, 1_000, false).unwrap());
        fs::write(&note, "dua").unwrap();
        assert!(!capture_at(&root, &path, 2_000, false).unwrap());
        assert!(capture_at(&root, &path, 2_000 + WINDOW_MS, false).unwrap());
        fs::write(&note, "\u{feff}dua").unwrap();
        assert!(!capture_at(&root, &path, 5_000 + 3 * WINDOW_MS, false).unwrap());
        let versions = list(&root, &path);
        assert_eq!(versions.len(), 2);
        assert_eq!(read(&root, &path, versions[1].id).unwrap(), "satu");
        assert_eq!(read(&root, &path, versions[0].id).unwrap(), "dua");
        fs::write(&note, "tiga").unwrap();
        assert!(capture_at(&root, &path, 2_100 + WINDOW_MS, true).unwrap());
        assert_eq!(list(&root, &path).len(), 3);
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn prunes_and_follows_renames() {
        let root = temp_root("history-prune");
        fs::create_dir_all(root.join("A")).unwrap();
        let note = root.join("A/b.md");
        let path = text(&note);
        for step in 0..60u64 {
            fs::write(&note, format!("v{step}")).unwrap();
            capture_at(&root, &path, 1_000 + step * WINDOW_MS, false).unwrap();
        }
        assert_eq!(list(&root, &path).len(), MAX_VERSIONS);
        let later = 1_000 + 59 * WINDOW_MS + KEEP_MS + WINDOW_MS;
        fs::write(&note, "akhir").unwrap();
        capture_at(&root, &path, later, false).unwrap();
        assert_eq!(list(&root, &path).len(), MIN_KEEP);

        fs::create_dir_all(root.join("B")).unwrap();
        fs::rename(root.join("A"), root.join("B/A")).unwrap();
        rename(&root, "A", "B/A");
        assert_eq!(list(&root, &text(&root.join("B/A/b.md"))).len(), MIN_KEEP);
        assert!(capture_at(&root, &text(&root.join(".onetype/x.md")), 0, true).is_ok());
        fs::remove_dir_all(root).ok();
    }
}
