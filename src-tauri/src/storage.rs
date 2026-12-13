use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_fs::FsExt;

use crate::error::{AppError, AppResult};
use crate::i18n::pick;
use crate::transfer::note_extension;

const SCAN_MAX_DEPTH: usize = 8;
const SCAN_MAX_DIRS: usize = 3000;
const SCAN_MAX_NOTES: usize = 10000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageDir {
    pub path: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderInfo {
    pub name: String,
    pub path: String,
    pub rel: String,
    pub parent: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteInfo {
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub size: u64,
    pub modified: u64,
    pub folder: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub folders: Vec<FolderInfo>,
    pub notes: Vec<NoteInfo>,
    pub truncated: bool,
}

pub fn join_rel(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

struct Walker {
    result: ScanResult,
    dirs: usize,
}

impl Walker {
    fn walk(&mut self, dir: &Path, rel: &str, depth: usize) -> bool {
        let Ok(entries) = fs::read_dir(dir) else {
            return false;
        };
        let mut visible_entries = false;
        let mut has_content = false;
        let mut subdirs = Vec::new();

        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            visible_entries = true;
            if file_type.is_dir() {
                subdirs.push(name);
                continue;
            }
            let Some(kind) = file_type.is_file().then(|| note_extension(&name)).flatten() else {
                continue;
            };
            if self.result.notes.len() >= SCAN_MAX_NOTES {
                self.result.truncated = true;
                continue;
            }
            let meta = entry.metadata().ok();
            let modified = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or_default();
            self.result.notes.push(NoteInfo {
                path: dir.join(&name).to_string_lossy().into_owned(),
                name,
                kind,
                size: meta.map(|m| m.len()).unwrap_or_default(),
                modified,
                folder: rel.to_string(),
            });
            has_content = true;
        }

        for name in subdirs {
            if depth >= SCAN_MAX_DEPTH || self.dirs >= SCAN_MAX_DIRS {
                self.result.truncated = true;
                continue;
            }
            self.dirs += 1;
            let path = dir.join(&name);
            let child_rel = join_rel(rel, &name);
            if self.walk(&path, &child_rel, depth + 1) {
                self.result.folders.push(FolderInfo {
                    name,
                    path: path.to_string_lossy().into_owned(),
                    rel: child_rel,
                    parent: rel.to_string(),
                });
                has_content = true;
            }
        }

        has_content || !visible_entries
    }
}

pub fn scan(root: &Path) -> AppResult<ScanResult> {
    fs::read_dir(root)?;
    let mut walker = Walker {
        result: ScanResult::default(),
        dirs: 0,
    };
    walker.walk(root, "", 1);
    Ok(walker.result)
}

#[derive(Default)]
pub struct StorageState(Mutex<Option<PathBuf>>);

impl StorageState {
    pub fn current(&self) -> Option<PathBuf> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set(&self, dir: PathBuf) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir);
    }
}

fn probe_writable(dir: &Path) -> AppResult<()> {
    let probe = dir.join(format!("onetype-probe-{}.tmp", std::process::id()));
    fs::write(&probe, b"")?;
    fs::remove_file(&probe)?;
    Ok(())
}

pub fn activate(app: &AppHandle, raw: &str) -> AppResult<StorageDir> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::invalid(pick(
            "Path folder kosong.",
            "The folder path is empty.",
        )));
    }
    let dir = PathBuf::from(trimmed);
    if !dir.is_absolute() {
        return Err(AppError::invalid(pick(
            "Path folder harus absolut.",
            "The folder path must be absolute.",
        )));
    }

    fs::create_dir_all(&dir)?;
    if !fs::metadata(&dir)?.is_dir() {
        return Err(AppError::invalid(pick(
            "Path yang dipilih bukan folder.",
            "The selected path is not a folder.",
        )));
    }
    probe_writable(&dir)?;

    app.fs_scope().allow_directory(&dir, true)?;
    app.asset_protocol_scope().allow_directory(&dir, true)?;

    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| trimmed.to_string());

    Ok(StorageDir {
        path: dir.to_string_lossy().into_owned(),
        name,
    })
}

#[tauri::command]
pub async fn storage_scan(state: State<'_, StorageState>) -> AppResult<ScanResult> {
    let root = state.current().ok_or_else(|| {
        AppError::invalid(pick(
            "Folder penyimpanan belum dipilih.",
            "No storage folder has been chosen yet.",
        ))
    })?;
    tauri::async_runtime::spawn_blocking(move || scan(&root))
        .await
        .map_err(|_| {
            AppError::invalid(pick(
                "Gagal memindai folder penyimpanan.",
                "Failed to scan the storage folder.",
            ))
        })?
}

#[tauri::command]
pub async fn storage_activate(
    app: AppHandle,
    state: State<'_, StorageState>,
    path: String,
) -> AppResult<StorageDir> {
    let dir = activate(&app, &path)?;
    state.set(PathBuf::from(&dir.path));
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_builds_folder_tree() {
        let root = std::env::temp_dir().join(format!("onetype-scan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("Kuliah/Semester 1")).unwrap();
        fs::create_dir_all(root.join("Kosong")).unwrap();
        fs::create_dir_all(root.join("Gambar")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(root.join("a.md"), "a").unwrap();
        fs::write(root.join("b.pdf"), "b").unwrap();
        fs::write(root.join("Kuliah/Semester 1/bab.TXT"), "bab").unwrap();
        fs::write(root.join("Gambar/foto.png"), "x").unwrap();
        fs::write(root.join(".git/x.md"), "x").unwrap();
        fs::write(root.join("c.md.onetype-tmp"), "x").unwrap();

        let result = scan(&root).unwrap();
        let mut folders: Vec<_> = result
            .folders
            .iter()
            .map(|f| (f.rel.as_str(), f.parent.as_str()))
            .collect();
        folders.sort();
        assert_eq!(
            folders,
            [
                ("Kosong", ""),
                ("Kuliah", ""),
                ("Kuliah/Semester 1", "Kuliah")
            ]
        );
        let mut notes: Vec<_> = result
            .notes
            .iter()
            .map(|n| (n.folder.as_str(), n.name.as_str(), n.kind))
            .collect();
        notes.sort();
        assert_eq!(
            notes,
            [("", "a.md", "md"), ("Kuliah/Semester 1", "bab.TXT", "txt")]
        );
        assert!(!result.truncated);
        fs::remove_dir_all(&root).unwrap();
    }
}
