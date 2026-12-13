use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::i18n::pick;
use crate::storage::StorageState;

pub const META_DIR: &str = ".onetype";

pub fn invalid(id: &'static str, en: &'static str) -> AppError {
    AppError::invalid(pick(id, en))
}

pub fn root(state: &State<'_, StorageState>) -> AppResult<PathBuf> {
    state.current().ok_or_else(|| {
        invalid(
            "Folder penyimpanan belum dipilih.",
            "No storage folder has been chosen yet.",
        )
    })
}

pub fn meta_dir(root: &Path, name: &str) -> PathBuf {
    root.join(META_DIR).join(name)
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

pub fn modified_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

pub fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub fn rel_string(rel: &Path) -> String {
    rel.components()
        .filter_map(|c| match c {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn rel_path(rel: &str) -> Option<PathBuf> {
    let mut path = PathBuf::new();
    for part in rel.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains(':') {
            return None;
        }
        path.push(part);
    }
    Some(path)
}

pub fn is_hidden_rel(rel: &str) -> bool {
    rel.split('/').any(|part| part.starts_with('.'))
}

pub struct Located {
    pub root: PathBuf,
    pub path: PathBuf,
    pub rel: String,
}

pub fn locate(root: &Path, raw: &str) -> AppResult<Located> {
    let canonical_root = fs::canonicalize(root)?;
    let path = fs::canonicalize(raw).map_err(|_| {
        invalid(
            "File atau folder tidak ditemukan.",
            "The file or folder was not found.",
        )
    })?;
    let rel = path
        .strip_prefix(&canonical_root)
        .map(rel_string)
        .map_err(|_| {
            invalid(
                "Hanya isi folder penyimpanan yang bisa dipakai.",
                "Only items in the storage folder can be used.",
            )
        })?;
    if rel.is_empty() || is_hidden_rel(&rel) {
        return Err(invalid(
            "Item ini tidak bisa dipakai.",
            "This item can't be used.",
        ));
    }
    Ok(Located {
        root: canonical_root,
        path,
        rel,
    })
}

pub fn locate_note(root: &Path, raw: &str) -> Option<Located> {
    let located = locate(root, raw).ok()?;
    located.path.is_file().then_some(located)
}

pub fn split_name(name: &str) -> (String, String) {
    match name.rsplit_once('.') {
        Some((base, ext)) if !base.is_empty() => (base.to_string(), format!(".{ext}")),
        _ => (name.to_string(), String::new()),
    }
}

pub fn unique_path(destination: &Path) -> AppResult<PathBuf> {
    if !destination.exists() {
        return Ok(destination.to_path_buf());
    }
    let dir = destination.parent().unwrap_or(Path::new(""));
    let name = destination
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (base, ext) = if destination.is_dir() {
        (name.clone(), String::new())
    } else {
        split_name(&name)
    };
    for attempt in 2..=999u32 {
        let candidate = dir.join(format!("{base} {attempt}{ext}"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(invalid(
        "Terlalu banyak file dengan nama yang sama.",
        "Too many files with the same name.",
    ))
}

pub fn write_atomic(path: &Path, data: &[u8]) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(".onetype-tmp");
    let temp = PathBuf::from(temp);
    fs::write(&temp, data)?;
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(error.into());
    }
    Ok(())
}

pub async fn blocking<T, F>(job: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|_| invalid("Proses gagal dijalankan.", "The task failed to run."))?
}

pub fn walk_files(root: &Path, mut visit: impl FnMut(&Path, &str)) {
    fn inner(dir: &Path, rel: &str, depth: usize, visit: &mut dyn FnMut(&Path, &str)) {
        if depth > 12 {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') || name.ends_with(".onetype-tmp") {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let child = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if kind.is_dir() {
                inner(&entry.path(), &child, depth + 1, visit);
            } else if kind.is_file() {
                visit(&entry.path(), &child);
            }
        }
    }
    inner(root, "", 0, &mut visit);
}

#[cfg(test)]
pub fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "onetype-{name}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::canonicalize(&root).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rel_path_rejects_escapes() {
        assert_eq!(rel_path("a/b.md"), Some(PathBuf::from("a").join("b.md")));
        assert_eq!(rel_path("../x"), None);
        assert_eq!(rel_path("C:/x"), None);
        assert!(is_hidden_rel(".onetype/trash"));
        assert!(!is_hidden_rel("Kuliah/a.md"));
    }

    #[test]
    fn unique_path_counts_up() {
        let root = temp_root("unique");
        fs::write(root.join("a.md"), "x").unwrap();
        fs::write(root.join("a 2.md"), "x").unwrap();
        fs::create_dir(root.join("Folder")).unwrap();
        assert_eq!(
            unique_path(&root.join("a.md")).unwrap(),
            root.join("a 3.md")
        );
        assert_eq!(unique_path(&root.join("b.md")).unwrap(), root.join("b.md"));
        assert_eq!(
            unique_path(&root.join("Folder")).unwrap(),
            root.join("Folder 2")
        );
        fs::remove_dir_all(root).ok();
    }
}
