#![cfg_attr(mobile, allow(dead_code, unused_imports))]

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_fs::FsExt;

pub const OPEN_EVENT: &str = "onetype://open-files";
const MAX_OPEN_BYTES: u64 = 10 * 1024 * 1024;
const TEMP_SUFFIX: &str = ".onetype-tmp";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenedFile {
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub size: u64,
    pub modified: u64,
}

#[derive(Default)]
pub struct OpenState(Mutex<Vec<OpenedFile>>);

pub fn openable_kind(name: &str) -> Option<&'static str> {
    let ext = Path::new(name).extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "md" | "markdown" => Some("md"),
        "txt" => Some("txt"),
        _ => None,
    }
}

fn absolute(raw: &Path, cwd: &Path) -> PathBuf {
    let joined = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        cwd.join(raw)
    };
    std::path::absolute(&joined).unwrap_or(joined)
}

pub fn inspect(raw: &OsStr, cwd: &Path) -> Option<OpenedFile> {
    let text = raw.to_str()?;
    if text.is_empty() || text.starts_with('-') {
        return None;
    }
    let path = absolute(Path::new(text), cwd);
    let name = path.file_name()?.to_str()?.to_string();
    let kind = openable_kind(&name)?;
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > MAX_OPEN_BYTES {
        return None;
    }
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default();
    Some(OpenedFile {
        path: path.to_string_lossy().into_owned(),
        name,
        kind,
        size: meta.len(),
        modified,
    })
}

fn allow<R: Runtime>(app: &AppHandle<R>, file: &OpenedFile) -> tauri::Result<()> {
    let path = PathBuf::from(&file.path);
    let scope = app.fs_scope();
    scope.allow_file(&path)?;
    scope.allow_file(format!("{}{TEMP_SUFFIX}", file.path))?;
    if let Some(parent) = path.parent() {
        app.asset_protocol_scope().allow_directory(parent, true)?;
    }
    Ok(())
}

pub fn queue<R: Runtime, S: AsRef<OsStr>>(app: &AppHandle<R>, args: &[S], cwd: &Path) {
    let files: Vec<OpenedFile> = args
        .iter()
        .filter_map(|arg| inspect(arg.as_ref(), cwd))
        .filter(|file| allow(app, file).is_ok())
        .collect();
    if files.is_empty() {
        return;
    }
    let state = app.state::<OpenState>();
    state
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .extend(files);
    let _ = app.emit(OPEN_EVENT, ());
}

#[tauri::command]
pub fn take_pending_opens(state: State<'_, OpenState>) -> Vec<OpenedFile> {
    std::mem::take(&mut *state.0.lock().unwrap_or_else(|e| e.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_accepts_notes_only() {
        let root = std::env::temp_dir().join(format!("onetype-open-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("a.md"), "# a").unwrap();
        fs::write(root.join("sub/B.Markdown"), "b").unwrap();
        fs::write(root.join("c.TXT"), "c").unwrap();
        fs::write(root.join("d.pdf"), "d").unwrap();
        fs::create_dir_all(root.join("folder.md")).unwrap();

        let a = inspect(OsStr::new("a.md"), &root).unwrap();
        assert_eq!(a.kind, "md");
        assert_eq!(a.name, "a.md");
        assert_eq!(a.size, 3);
        assert_eq!(PathBuf::from(&a.path), root.join("a.md"));

        let b = inspect(root.join("sub/B.Markdown").as_os_str(), Path::new("/")).unwrap();
        assert_eq!(b.kind, "md");
        let c = inspect(OsStr::new("./c.TXT"), &root).unwrap();
        assert_eq!(c.kind, "txt");
        assert_eq!(PathBuf::from(&c.path), root.join("c.TXT"));

        assert!(inspect(OsStr::new("d.pdf"), &root).is_none());
        assert!(inspect(OsStr::new("missing.md"), &root).is_none());
        assert!(inspect(OsStr::new("folder.md"), &root).is_none());
        assert!(inspect(OsStr::new("--flag"), &root).is_none());
        assert!(inspect(OsStr::new(""), &root).is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}
