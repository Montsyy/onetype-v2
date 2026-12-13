use std::fs;
use std::path::{Path, PathBuf};

use rand::Rng;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::AppResult;
use crate::library::{self, invalid, meta_dir, now_ms, text};
use crate::storage::StorageState;
use crate::transfer::note_extension;

const KEEP_DAYS: u64 = 30;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrashItem {
    pub id: String,
    pub name: String,
    pub location: String,
    pub folder: bool,
    pub deleted: u64,
    pub notes: usize,
    pub size: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    pub path: String,
    pub rel: String,
    pub folder: bool,
    pub renamed: bool,
}

fn trash_dir(root: &Path) -> PathBuf {
    meta_dir(root, "trash")
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn read_item(root: &Path, id: &str) -> AppResult<TrashItem> {
    if !valid_id(id) {
        return Err(invalid("Item tidak valid.", "The item is not valid."));
    }
    let data = fs::read(trash_dir(root).join(format!("{id}.json"))).map_err(|_| {
        invalid(
            "Item tidak ada di tempat sampah.",
            "The item is no longer in the trash.",
        )
    })?;
    serde_json::from_slice(&data)
        .map_err(|_| invalid("Data tempat sampah rusak.", "The trash data is damaged."))
}

fn measure(path: &Path) -> (usize, u64) {
    if path.is_file() {
        let size = fs::metadata(path).map(|m| m.len()).unwrap_or_default();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return (usize::from(note_extension(&name).is_some()), size);
    }
    let mut notes = 0;
    let mut size = 0;
    library::walk_files(path, |file, rel| {
        size += fs::metadata(file).map(|m| m.len()).unwrap_or_default();
        if note_extension(rel).is_some() {
            notes += 1;
        }
    });
    (notes, size)
}

pub fn move_to_trash(root: &Path, raw: &str) -> AppResult<TrashItem> {
    let located = library::locate(root, raw)?;
    let folder = located.path.is_dir();
    let (notes, size) = measure(&located.path);
    let name = located
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| invalid("Nama tidak valid.", "The name is not valid."))?;
    let location = located
        .rel
        .rsplit_once('/')
        .map(|(parent, _)| parent.to_string())
        .unwrap_or_default();
    let deleted = now_ms();
    let id = format!("{deleted}-{:04x}", rand::rng().random::<u16>());
    let dir = trash_dir(&located.root);
    let holder = dir.join(&id);
    fs::create_dir_all(&holder)?;
    if let Err(error) = fs::rename(&located.path, holder.join(&name)) {
        let _ = fs::remove_dir_all(&holder);
        return Err(error.into());
    }
    let item = TrashItem {
        id: id.clone(),
        name,
        location,
        folder,
        deleted,
        notes,
        size,
    };
    let json = serde_json::to_vec(&item).map_err(|_| {
        invalid(
            "Gagal mencatat tempat sampah.",
            "Failed to record the trash item.",
        )
    })?;
    fs::write(dir.join(format!("{id}.json")), json)?;
    Ok(item)
}

fn remove_entry(root: &Path, id: &str) {
    let dir = trash_dir(root);
    let _ = fs::remove_dir_all(dir.join(id));
    let _ = fs::remove_file(dir.join(format!("{id}.json")));
}

pub fn list(root: &Path, now: u64) -> Vec<TrashItem> {
    let dir = trash_dir(root);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".json") else {
            if entry.path().is_dir() && !dir.join(format!("{name}.json")).exists() {
                let _ = fs::remove_dir_all(entry.path());
            }
            continue;
        };
        let Ok(item) = read_item(root, id) else {
            continue;
        };
        if now.saturating_sub(item.deleted) > KEEP_DAYS * DAY_MS || !dir.join(id).exists() {
            remove_entry(root, id);
            continue;
        }
        items.push(item);
    }
    items.sort_by_key(|item| std::cmp::Reverse(item.deleted));
    items
}

pub fn restore(root: &Path, id: &str) -> AppResult<Restored> {
    let item = read_item(root, id)?;
    let root = fs::canonicalize(root)?;
    let source = trash_dir(&root).join(id).join(&item.name);
    if !source.exists() {
        remove_entry(&root, id);
        return Err(invalid(
            "Item tidak ada di tempat sampah.",
            "The item is no longer in the trash.",
        ));
    }
    let parent_rel = library::rel_path(&item.location)
        .filter(|_| !library::is_hidden_rel(&item.location))
        .unwrap_or_default();
    let parent = root.join(parent_rel);
    fs::create_dir_all(&parent)?;
    let wanted = parent.join(&item.name);
    let destination = library::unique_path(&wanted)?;
    fs::rename(&source, &destination)?;
    remove_entry(&root, id);
    let rel = destination
        .strip_prefix(&root)
        .map(library::rel_string)
        .unwrap_or_default();
    Ok(Restored {
        path: text(&destination),
        rel,
        folder: item.folder,
        renamed: destination != wanted,
    })
}

pub fn delete(root: &Path, id: &str) -> AppResult<()> {
    read_item(root, id)?;
    remove_entry(root, id);
    Ok(())
}

pub fn empty(root: &Path) -> AppResult<()> {
    let dir = trash_dir(root);
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn trash_move(state: State<'_, StorageState>, path: String) -> AppResult<TrashItem> {
    let root = library::root(&state)?;
    library::blocking(move || move_to_trash(&root, &path)).await
}

#[tauri::command]
pub async fn trash_list(state: State<'_, StorageState>) -> AppResult<Vec<TrashItem>> {
    let root = library::root(&state)?;
    library::blocking(move || Ok(list(&root, now_ms()))).await
}

#[tauri::command]
pub async fn trash_restore(state: State<'_, StorageState>, id: String) -> AppResult<Restored> {
    let root = library::root(&state)?;
    library::blocking(move || restore(&root, &id)).await
}

#[tauri::command]
pub async fn trash_delete(state: State<'_, StorageState>, id: String) -> AppResult<()> {
    let root = library::root(&state)?;
    library::blocking(move || delete(&root, &id)).await
}

#[tauri::command]
pub async fn trash_empty(state: State<'_, StorageState>) -> AppResult<()> {
    let root = library::root(&state)?;
    library::blocking(move || empty(&root)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::temp_root;

    #[test]
    fn trash_round_trip() {
        let root = temp_root("trash");
        fs::create_dir_all(root.join("Kuliah/Bab")).unwrap();
        fs::write(root.join("Kuliah/a.md"), "a").unwrap();
        fs::write(root.join("Kuliah/Bab/b.md"), "bb").unwrap();
        fs::write(root.join("Kuliah/Bab/c.png"), "ccc").unwrap();

        let note = move_to_trash(&root, &text(&root.join("Kuliah/a.md"))).unwrap();
        assert_eq!(
            (note.name.as_str(), note.location.as_str(), note.folder),
            ("a.md", "Kuliah", false)
        );
        assert!(!root.join("Kuliah/a.md").exists());

        let folder = move_to_trash(&root, &text(&root.join("Kuliah/Bab"))).unwrap();
        assert!(folder.folder);
        assert_eq!((folder.notes, folder.size), (1, 5));

        let items = list(&root, now_ms());
        assert_eq!(items.len(), 2);

        fs::write(root.join("Kuliah/a.md"), "baru").unwrap();
        let restored = restore(&root, &note.id).unwrap();
        assert!(restored.renamed);
        assert_eq!(restored.rel, "Kuliah/a 2.md");
        assert_eq!(fs::read_to_string(root.join("Kuliah/a 2.md")).unwrap(), "a");

        fs::remove_dir_all(root.join("Kuliah")).unwrap();
        let back = restore(&root, &folder.id).unwrap();
        assert_eq!(back.rel, "Kuliah/Bab");
        assert!(root.join("Kuliah/Bab/c.png").exists());
        assert!(list(&root, now_ms()).is_empty());
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn trash_expires_and_rejects_bad_input() {
        let root = temp_root("trash-old");
        fs::write(root.join("x.md"), "x").unwrap();
        let item = move_to_trash(&root, &text(&root.join("x.md"))).unwrap();
        assert!(list(&root, item.deleted + 31 * DAY_MS).is_empty());
        assert!(!trash_dir(&root).join(&item.id).exists());
        assert!(move_to_trash(&root, &text(&root)).is_err());
        assert!(restore(&root, "../x").is_err());
        fs::remove_dir_all(root).ok();
    }
}
