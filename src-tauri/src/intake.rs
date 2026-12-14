use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::State;

use crate::backup::place;
use crate::error::AppResult;
use crate::images::is_image_name;
use crate::library::{self, invalid};
use crate::storage::StorageState;
use crate::transfer::note_extension;
use crate::transfer::protocol::{sanitize_component, sanitize_folder, MAX_FILE_SIZE};

const MAX_FILES: usize = 2000;
const MAX_TOTAL: u64 = 500 * 1024 * 1024;
const MAX_DEPTH: usize = 8;
const DRAG_DIR: &str = "onetype-drag";
const DRAG_KEEP_MS: u64 = 60 * 60 * 1000;

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntakeSummary {
    pub added: Vec<String>,
    pub renamed: usize,
    pub identical: usize,
    pub unsupported: Vec<String>,
    pub failed: Vec<String>,
}

#[derive(Debug)]
pub struct DragFile {
    pub file: String,
}

fn decode(data: &[u8]) -> Option<Vec<u8>> {
    if data.iter().take(8192).any(|byte| *byte == 0)
        && !data.starts_with(&[0xFF, 0xFE])
        && !data.starts_with(&[0xFE, 0xFF])
    {
        return None;
    }
    if let Some(rest) = data.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return Some(String::from_utf16_lossy(&units).into_bytes());
    }
    if let Some(rest) = data.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        return Some(String::from_utf16_lossy(&units).into_bytes());
    }
    let body = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    Some(String::from_utf8_lossy(body).into_owned().into_bytes())
}

fn folder_dir(root: &Path, folder: &str) -> AppResult<(PathBuf, String)> {
    let parts = sanitize_folder(folder);
    if parts.iter().any(|part| part.starts_with('.')) {
        return Err(invalid(
            "Folder tujuan tidak valid.",
            "The destination folder is invalid.",
        ));
    }
    let rel = parts.join("/");
    let mut dir = root.to_path_buf();
    for part in &parts {
        dir.push(part);
    }
    Ok((dir, rel))
}

fn clean_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned = sanitize_component(last)?;
    (!cleaned.starts_with('.')).then_some(cleaned)
}

fn store(
    root: &Path,
    dir: &Path,
    name: &str,
    data: &[u8],
    summary: &mut IntakeSummary,
) -> AppResult<()> {
    let content = if note_extension(name).is_some() {
        decode(data).ok_or_else(|| invalid("File ini bukan teks.", "This file isn't text."))?
    } else {
        data.to_vec()
    };
    let target = dir.join(name);
    if target.is_dir() {
        return Err(invalid(
            "Sudah ada folder dengan nama yang sama.",
            "A folder with the same name already exists.",
        ));
    }
    let destination = if target.exists() {
        place(&target, &content)?
    } else {
        Some(target.clone())
    };
    let Some(destination) = destination else {
        summary.identical += 1;
        return Ok(());
    };
    if destination != target {
        summary.renamed += 1;
    }
    library::write_atomic(&destination, &content)?;
    let rel = destination
        .strip_prefix(root)
        .map(library::rel_string)
        .unwrap_or_else(|_| library::text(&destination));
    summary.added.push(rel);
    Ok(())
}

pub fn add_bytes(root: &Path, folder: &str, name: &str, data: &[u8]) -> AppResult<IntakeSummary> {
    let mut summary = IntakeSummary::default();
    let (dir, _) = folder_dir(root, folder)?;
    let Some(clean) = clean_name(name).filter(|clean| note_extension(clean).is_some()) else {
        summary.unsupported.push(name.to_string());
        return Ok(summary);
    };
    if data.len() as u64 > MAX_FILE_SIZE {
        summary.failed.push(name.to_string());
        return Ok(summary);
    }
    if store(root, &dir, &clean, data, &mut summary).is_err() {
        summary.failed.push(name.to_string());
    }
    Ok(summary)
}

fn collect(dir: &Path, rel: &str, depth: usize, out: &mut Vec<(PathBuf, String)>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.starts_with('.') {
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
            collect(&entry.path(), &child, depth + 1, out);
        } else if kind.is_file() && (note_extension(&name).is_some() || is_image_name(&name)) {
            out.push((entry.path(), child));
        }
        if out.len() >= MAX_FILES {
            return;
        }
    }
}

fn inside(root: &Path, path: &Path) -> bool {
    match (fs::canonicalize(root), fs::canonicalize(path)) {
        (Ok(root), Ok(path)) => path.starts_with(root),
        _ => false,
    }
}

pub fn add_paths(root: &Path, folder: &str, paths: &[String]) -> AppResult<IntakeSummary> {
    let mut summary = IntakeSummary::default();
    let (base, _) = folder_dir(root, folder)?;
    let mut total = 0u64;
    for raw in paths {
        let path = PathBuf::from(raw);
        let display = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| raw.clone());
        if path.is_dir() {
            if inside(root, &path) || inside(&path, root) {
                summary.unsupported.push(display);
                continue;
            }
            let Some(top) = clean_name(&display) else {
                summary.unsupported.push(display);
                continue;
            };
            let mut files = Vec::new();
            collect(&path, "", 0, &mut files);
            if files.is_empty() {
                summary.unsupported.push(display);
                continue;
            }
            for (file, rel) in files {
                let mut dir = base.join(&top);
                let parts: Vec<&str> = rel.split('/').collect();
                let mut ok = true;
                for part in &parts[..parts.len() - 1] {
                    match clean_name(part) {
                        Some(clean) => dir.push(clean),
                        None => ok = false,
                    }
                }
                let name = parts.last().and_then(|name| clean_name(name));
                let size = fs::metadata(&file)
                    .map(|meta| meta.len())
                    .unwrap_or(u64::MAX);
                let (true, Some(name)) = (ok, name) else {
                    summary.failed.push(rel);
                    continue;
                };
                if size > MAX_FILE_SIZE.max(25 * 1024 * 1024) || total + size > MAX_TOTAL {
                    summary.failed.push(rel);
                    continue;
                }
                total += size;
                let result = fs::read(&file)
                    .map_err(Into::into)
                    .and_then(|data| store(root, &dir, &name, &data, &mut summary));
                if result.is_err() {
                    summary.failed.push(rel);
                }
            }
        } else if path.is_file() {
            let Some(name) = clean_name(&display).filter(|name| note_extension(name).is_some())
            else {
                summary.unsupported.push(display);
                continue;
            };
            let size = fs::metadata(&path)
                .map(|meta| meta.len())
                .unwrap_or(u64::MAX);
            if size > MAX_FILE_SIZE || total + size > MAX_TOTAL {
                summary.failed.push(display);
                continue;
            }
            total += size;
            let result = fs::read(&path)
                .map_err(Into::into)
                .and_then(|data| store(root, &base, &name, &data, &mut summary));
            if result.is_err() {
                summary.failed.push(display);
            }
        } else {
            summary.unsupported.push(display);
        }
    }
    Ok(summary)
}

fn header(request: &Request<'_>, key: &str) -> Option<String> {
    let raw = request.headers().get(key)?.to_str().ok()?;
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn clean_drag_dir(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = library::now_ms();
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .map(|meta| now.saturating_sub(library::modified_ms(&meta)) > DRAG_KEEP_MS)
            .unwrap_or(false);
        if old && entry.path().is_dir() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

pub fn prepare_drag(root: &Path, path: &str, temp: &Path) -> AppResult<DragFile> {
    let located = library::locate_note(root, path)
        .ok_or_else(|| invalid("File tidak ditemukan.", "The file was not found."))?;
    let dir = temp.join(DRAG_DIR);
    clean_drag_dir(&dir);
    let slot = dir.join(library::now_ms().to_string());
    fs::create_dir_all(&slot)?;
    let name = located
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Catatan.md".to_string());
    let file = slot.join(&name);
    fs::copy(&located.path, &file)?;
    Ok(DragFile {
        file: library::text(&file),
    })
}

#[tauri::command]
pub async fn intake_paths(
    state: State<'_, StorageState>,
    folder: String,
    paths: Vec<String>,
) -> AppResult<IntakeSummary> {
    let root = library::root(&state)?;
    library::blocking(move || add_paths(&root, &folder, &paths)).await
}

#[tauri::command]
pub async fn intake_file(
    state: State<'_, StorageState>,
    request: Request<'_>,
) -> AppResult<IntakeSummary> {
    let root = library::root(&state)?;
    let InvokeBody::Raw(data) = request.body() else {
        return Err(invalid(
            "Data file tidak valid.",
            "The file data is invalid.",
        ));
    };
    let folder = header(&request, "x-folder").unwrap_or_default();
    let name = header(&request, "x-name").unwrap_or_default();
    let data = data.clone();
    library::blocking(move || add_bytes(&root, &folder, &name, &data)).await
}

#[cfg(windows)]
fn begin_drag(window: &tauri::WebviewWindow, file: &Path) -> AppResult<()> {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{IDropSource, DROPEFFECT_COPY};
    use windows::Win32::UI::Shell::{
        BHID_DataObject, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop,
    };

    let failed = || invalid("Gagal memulai seret.", "Couldn't start dragging.");
    let raw = window.hwnd().map_err(|_| failed())?.0 as isize;
    let path = file.as_os_str().to_owned();
    window
        .run_on_main_thread(move || unsafe {
            let hwnd = HWND(raw as *mut std::ffi::c_void);
            let path = HSTRING::from(path.as_os_str());
            let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&path, None) else {
                return;
            };
            let Ok(data) = item.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) else {
                return;
            };
            let _ = SHDoDragDrop(Some(hwnd), &data, None::<&IDropSource>, DROPEFFECT_COPY);
        })
        .map_err(|_| failed())
}

#[cfg(target_os = "linux")]
fn begin_drag(window: &tauri::WebviewWindow, file: &Path) -> AppResult<()> {
    use gtk::glib;
    use gtk::prelude::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    let failed = || invalid("Gagal memulai seret.", "Couldn't start dragging.");
    let uri = glib::filename_to_uri(file, None)
        .map_err(|_| failed())?
        .to_string();
    let handle = window.clone();
    window
        .run_on_main_thread(move || {
            let Ok(gtk_window) = handle.gtk_window() else {
                return;
            };
            let targets = gtk::TargetList::new(&[gtk::TargetEntry::new(
                "text/uri-list",
                gtk::TargetFlags::OTHER_APP,
                0,
            )]);
            let handlers: Rc<RefCell<Vec<glib::SignalHandlerId>>> =
                Rc::new(RefCell::new(Vec::new()));
            let data_handler = gtk_window.connect_drag_data_get(move |_, _, data, _, _| {
                data.set_uris(&[uri.as_str()]);
            });
            handlers.borrow_mut().push(data_handler);
            let stored = handlers.clone();
            let end_handler = gtk_window.connect_drag_end(move |widget, _| {
                for id in stored.borrow_mut().drain(..) {
                    widget.disconnect(id);
                }
            });
            handlers.borrow_mut().push(end_handler);
            gtk_window.drag_begin_with_coordinates(
                &targets,
                gtk::gdk::DragAction::COPY,
                1,
                None,
                -1,
                -1,
            );
        })
        .map_err(|_| failed())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn begin_drag(_window: &tauri::WebviewWindow, _file: &Path) -> AppResult<()> {
    Err(invalid(
        "Seret keluar belum didukung di perangkat ini.",
        "Dragging out isn't supported on this device yet.",
    ))
}

#[tauri::command]
pub async fn drag_start(
    window: tauri::WebviewWindow,
    state: State<'_, StorageState>,
    path: String,
) -> AppResult<()> {
    let root = library::root(&state)?;
    let prepared =
        library::blocking(move || prepare_drag(&root, &path, &std::env::temp_dir())).await?;
    begin_drag(&window, Path::new(&prepared.file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_bytes_without_overwriting() {
        let root = library::temp_root("intake-bytes");
        let first = add_bytes(&root, "Kuliah", "catatan.md", b"halo").unwrap();
        assert_eq!(first.added, vec!["Kuliah/catatan.md"]);
        let same = add_bytes(&root, "Kuliah", "catatan.md", b"halo").unwrap();
        assert_eq!(same.identical, 1);
        let other = add_bytes(&root, "Kuliah", "catatan.md", b"beda").unwrap();
        assert_eq!(other.added, vec!["Kuliah/catatan 2.md"]);
        assert_eq!(other.renamed, 1);
        let exe = add_bytes(&root, "", "setup.exe", b"MZ").unwrap();
        assert_eq!(exe.unsupported, vec!["setup.exe"]);
        let binary = add_bytes(&root, "", "x.txt", &[0, 1, 2]).unwrap();
        assert_eq!(binary.failed, vec!["x.txt"]);
        let bom = add_bytes(&root, "", "bom.txt", &[0xEF, 0xBB, 0xBF, b'a']).unwrap();
        assert_eq!(bom.added, vec!["bom.txt"]);
        assert_eq!(fs::read(root.join("bom.txt")).unwrap(), b"a");
        let hidden = add_bytes(&root, ".onetype/../x", "a.md", b"a").unwrap();
        assert!(hidden.added.iter().all(|rel| !rel.starts_with('.')));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn imports_paths_and_folders() {
        let root = library::temp_root("intake-root");
        let source = library::temp_root("intake-source");
        fs::write(source.join("a.md"), "a").unwrap();
        fs::write(source.join("tool.exe"), "x").unwrap();
        let folder = source.join("Proyek");
        fs::create_dir_all(folder.join("assets")).unwrap();
        fs::create_dir_all(folder.join(".git")).unwrap();
        fs::write(folder.join("b.txt"), "b").unwrap();
        fs::write(folder.join("assets/g.png"), [137, 80, 78, 71]).unwrap();
        fs::write(folder.join(".git/config"), "x").unwrap();
        fs::write(folder.join("data.bin"), "x").unwrap();
        let paths = vec![
            library::text(&source.join("a.md")),
            library::text(&source.join("tool.exe")),
            library::text(&folder),
        ];
        let summary = add_paths(&root, "Masuk", &paths).unwrap();
        let mut added = summary.added.clone();
        added.sort();
        assert_eq!(
            added,
            vec![
                "Masuk/Proyek/assets/g.png",
                "Masuk/Proyek/b.txt",
                "Masuk/a.md"
            ]
        );
        assert_eq!(summary.unsupported, vec!["tool.exe"]);
        assert!(source.join("a.md").is_file());
        let inside = add_paths(&root, "", &[library::text(&root.join("Masuk"))]).unwrap();
        assert_eq!(inside.unsupported.len(), 1);
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&source);
    }

    #[test]
    fn prepares_drag_copy() {
        let root = library::temp_root("drag-root");
        let temp = library::temp_root("drag-temp");
        fs::write(root.join("n.md"), "isi").unwrap();
        let drag = prepare_drag(&root, &library::text(&root.join("n.md")), &temp).unwrap();
        assert!(drag.file.ends_with("n.md"));
        assert_eq!(fs::read_to_string(&drag.file).unwrap(), "isi");
        assert!(root.join("n.md").is_file());
        assert!(prepare_drag(&root, &library::text(&temp.join("x.md")), &temp).is_err());
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&temp);
    }
}
