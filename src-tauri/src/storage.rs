use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_fs::FsExt;

use crate::error::{AppError, AppResult};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageDir {
    pub path: String,
    pub name: String,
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
        return Err(AppError::invalid("Path folder kosong"));
    }
    let dir = PathBuf::from(trimmed);
    if !dir.is_absolute() {
        return Err(AppError::invalid("Path folder harus absolut"));
    }

    fs::create_dir_all(&dir)?;
    if !fs::metadata(&dir)?.is_dir() {
        return Err(AppError::invalid("Path yang dipilih bukan folder"));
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
pub async fn storage_activate(app: AppHandle, path: String) -> AppResult<StorageDir> {
    activate(&app, &path)
}
