use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::State;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::AppResult;
use crate::library::{self, invalid};
use crate::storage::StorageState;

const MANIFEST: &str = "onetype-backup.json";
const MAX_TOTAL: u64 = 1024 * 1024 * 1024;
const MAX_ENTRY: u64 = 256 * 1024 * 1024;
const MAX_ENTRIES: usize = 50_000;

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub added: usize,
    pub identical: usize,
    pub renamed: Vec<String>,
    pub skipped: usize,
}

fn too_large() -> crate::error::AppError {
    invalid(
        "Cadangan terlalu besar (maksimal 1 GB).",
        "The backup is too large (1 GB at most).",
    )
}

pub fn export(root: &Path, created: u64) -> AppResult<Vec<u8>> {
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    library::walk_files(root, |path, rel| {
        files.push((path.to_path_buf(), rel.to_string()))
    });
    files.sort_by(|a, b| a.1.cmp(&b.1));
    let mut total = 0u64;
    for (path, _) in &files {
        total += fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
        if total > MAX_TOTAL {
            return Err(too_large());
        }
    }
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(total > u32::MAX as u64);
    let manifest = serde_json::json!({
        "app": "OneType",
        "version": env!("CARGO_PKG_VERSION"),
        "created": created,
        "files": files.len(),
    });
    writer
        .start_file(MANIFEST, options)
        .map_err(|error| invalid_zip(&error))?;
    writer.write_all(manifest.to_string().as_bytes())?;
    for (path, rel) in &files {
        let Ok(data) = fs::read(path) else {
            continue;
        };
        writer
            .start_file(rel.as_str(), options)
            .map_err(|error| invalid_zip(&error))?;
        writer.write_all(&data)?;
    }
    let cursor = writer.finish().map_err(|error| invalid_zip(&error))?;
    Ok(cursor.into_inner())
}

fn invalid_zip(error: &zip::result::ZipError) -> crate::error::AppError {
    crate::error::AppError::invalid(format!(
        "{}: {error}",
        crate::i18n::pick("File ZIP tidak valid", "Invalid ZIP file")
    ))
}

fn safe_rel(name: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for component in name.components() {
        match component {
            Component::Normal(part) => {
                let part = part.to_str()?;
                if part.starts_with('.') || part.ends_with(".onetype-tmp") || part.contains(':') {
                    return None;
                }
                parts.push(part.to_string());
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    if parts.is_empty() || parts.len() > 16 {
        return None;
    }
    Some(parts.join("/"))
}

pub(crate) fn same(path: &Path, content: &[u8]) -> bool {
    fs::metadata(path)
        .map(|meta| meta.len() == content.len() as u64)
        .unwrap_or(false)
        && fs::read(path)
            .map(|existing| existing == content)
            .unwrap_or(false)
}

pub(crate) fn place(target: &Path, content: &[u8]) -> AppResult<Option<PathBuf>> {
    if same(target, content) {
        return Ok(None);
    }
    let dir = target.parent().unwrap_or(Path::new(""));
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (base, ext) = library::split_name(&name);
    for attempt in 2..=999u32 {
        let candidate = dir.join(format!("{base} {attempt}{ext}"));
        if !candidate.exists() {
            return Ok(Some(candidate));
        }
        if same(&candidate, content) {
            return Ok(None);
        }
    }
    Err(invalid(
        "Terlalu banyak file dengan nama yang sama.",
        "Too many files with the same name.",
    ))
}

pub fn import(root: &Path, data: &[u8]) -> AppResult<ImportSummary> {
    let mut archive = ZipArchive::new(Cursor::new(data)).map_err(|error| invalid_zip(&error))?;
    if archive.len() > MAX_ENTRIES {
        return Err(invalid(
            "Cadangan berisi terlalu banyak file.",
            "The backup contains too many files.",
        ));
    }
    let mut summary = ImportSummary::default();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| invalid_zip(&error))?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = entry.enclosed_name().as_deref().and_then(safe_rel) else {
            summary.skipped += 1;
            continue;
        };
        if rel == MANIFEST {
            continue;
        }
        if entry.size() > MAX_ENTRY {
            summary.skipped += 1;
            continue;
        }
        let mut content = Vec::new();
        (&mut entry).take(MAX_ENTRY + 1).read_to_end(&mut content)?;
        if content.len() as u64 > MAX_ENTRY {
            summary.skipped += 1;
            continue;
        }
        total += content.len() as u64;
        if total > MAX_TOTAL {
            return Err(too_large());
        }
        let Some(target) = library::rel_path(&rel).map(|path| root.join(path)) else {
            summary.skipped += 1;
            continue;
        };
        if target.is_dir() {
            summary.skipped += 1;
            continue;
        }
        if target.exists() {
            match place(&target, &content)? {
                None => summary.identical += 1,
                Some(unique) => {
                    library::write_atomic(&unique, &content)?;
                    let rel = unique
                        .strip_prefix(root)
                        .map(library::rel_string)
                        .unwrap_or(rel);
                    summary.renamed.push(rel);
                }
            }
            continue;
        }
        library::write_atomic(&target, &content)?;
        summary.added += 1;
    }
    Ok(summary)
}

#[tauri::command]
pub async fn backup_export(state: State<'_, StorageState>) -> AppResult<Response> {
    let root = library::root(&state)?;
    let bytes = library::blocking(move || export(&root, library::now_ms())).await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
pub async fn backup_import(
    state: State<'_, StorageState>,
    request: Request<'_>,
) -> AppResult<ImportSummary> {
    let root = library::root(&state)?;
    let InvokeBody::Raw(data) = request.body() else {
        return Err(invalid(
            "Data cadangan tidak valid.",
            "The backup data is invalid.",
        ));
    };
    let data = data.clone();
    library::blocking(move || import(&root, &data)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::temp_root;

    #[test]
    fn round_trip_without_overwriting() {
        let source = temp_root("backup-source");
        fs::create_dir_all(source.join("Kuliah/assets")).unwrap();
        fs::create_dir_all(source.join(".onetype/history")).unwrap();
        fs::write(source.join("Kuliah/Bab.md"), "bab").unwrap();
        fs::write(source.join("Kuliah/assets/a.png"), [1u8, 2, 3]).unwrap();
        fs::write(source.join("Lain.txt"), "lain").unwrap();
        fs::write(source.join(".onetype/history/x.txt"), "rahasia").unwrap();
        let bytes = export(&source, 1).unwrap();

        let target = temp_root("backup-target");
        fs::create_dir_all(target.join("Kuliah")).unwrap();
        fs::write(target.join("Kuliah/Bab.md"), "bab").unwrap();
        fs::write(target.join("Lain.txt"), "berbeda").unwrap();
        let summary = import(&target, &bytes).unwrap();
        assert_eq!(summary.added, 1);
        assert_eq!(summary.identical, 1);
        assert_eq!(summary.renamed, vec!["Lain 2.txt".to_string()]);
        assert_eq!(
            fs::read_to_string(target.join("Lain.txt")).unwrap(),
            "berbeda"
        );
        assert_eq!(
            fs::read_to_string(target.join("Lain 2.txt")).unwrap(),
            "lain"
        );
        assert_eq!(
            fs::read(target.join("Kuliah/assets/a.png")).unwrap(),
            vec![1, 2, 3]
        );
        assert!(!target.join(".onetype").exists());
        assert!(!target.join(MANIFEST).exists());

        let again = import(&target, &bytes).unwrap();
        assert_eq!(again.added, 0);
        assert_eq!(again.identical, 3);
        assert!(import(&target, b"bukan zip").is_err());
        let _ = fs::remove_dir_all(&source);
        let _ = fs::remove_dir_all(&target);
    }

    #[test]
    fn rejects_unsafe_entries() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        for name in [
            "../luar.md",
            ".onetype/trash/x.md",
            "ok/catatan.md",
            "a/.rahasia.md",
        ] {
            writer.start_file(name, options).unwrap();
            writer.write_all(b"isi").unwrap();
        }
        let bytes = writer.finish().unwrap().into_inner();
        let target = temp_root("backup-unsafe");
        let summary = import(&target, &bytes).unwrap();
        assert_eq!(summary.added, 1);
        assert_eq!(summary.skipped, 3);
        assert!(target.join("ok/catatan.md").is_file());
        assert!(!target.parent().unwrap().join("luar.md").exists());
        let _ = fs::remove_dir_all(&target);
    }
}
