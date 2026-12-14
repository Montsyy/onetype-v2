use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::auth::sha256_hex;
use crate::error::AppResult;
use crate::history;
use crate::images::is_image_name;
use crate::library::{self, invalid, meta_dir};
use crate::transfer::note_extension;
use crate::trash;

pub const MAX_SYNC_FILE: u64 = 25 * 1024 * 1024;
pub const MAX_SYNC_ENTRIES: usize = 20_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub rel: String,
    pub size: u64,
    pub modified: u64,
    pub hash: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Plan {
    pub pull: Vec<String>,
    pub push: Vec<String>,
    pub delete_local: Vec<String>,
    pub delete_remote: Vec<String>,
    pub conflicts: Vec<String>,
    pub same: Vec<String>,
}

#[derive(Default)]
pub struct HashCache(Mutex<HashMap<PathBuf, (u64, u64, String)>>);

impl HashCache {
    fn hash(&self, path: &Path, size: u64, modified: u64) -> Option<String> {
        if let Some((cached_size, cached_modified, hash)) =
            self.0.lock().unwrap_or_else(|e| e.into_inner()).get(path)
        {
            if *cached_size == size && *cached_modified == modified {
                return Some(hash.clone());
            }
        }
        let data = fs::read(path).ok()?;
        let hash = sha256_hex(&data);
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(path.to_path_buf(), (size, modified, hash.clone()));
        Some(hash)
    }
}

pub fn syncable(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    note_extension(name).is_some() || is_image_name(name)
}

pub fn manifest(root: &Path, cache: &HashCache) -> Vec<Entry> {
    let mut entries = Vec::new();
    library::walk_files(root, |path, rel| {
        if entries.len() >= MAX_SYNC_ENTRIES || !syncable(rel) {
            return;
        }
        let Ok(meta) = fs::metadata(path) else {
            return;
        };
        if meta.len() > MAX_SYNC_FILE {
            return;
        }
        let modified = library::modified_ms(&meta);
        if let Some(hash) = cache.hash(path, meta.len(), modified) {
            entries.push(Entry {
                rel: rel.to_string(),
                size: meta.len(),
                modified,
                hash,
            });
        }
    });
    entries.sort_by(|a, b| a.rel.cmp(&b.rel));
    entries
}

fn base_path(root: &Path, peer: &str) -> PathBuf {
    meta_dir(root, "sync").join(format!("{peer}.json"))
}

pub fn load_base(root: &Path, peer: &str) -> HashMap<String, String> {
    fs::read(base_path(root, peer))
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default()
}

pub fn save_base(root: &Path, peer: &str, base: &HashMap<String, String>) -> AppResult<()> {
    let data = serde_json::to_vec(base).unwrap_or_default();
    library::write_atomic(&base_path(root, peer), &data)
}

pub fn forget_base(root: &Path, peer: &str) {
    let _ = fs::remove_file(base_path(root, peer));
}

pub fn plan(local: &[Entry], remote: &[Entry], base: &HashMap<String, String>) -> Plan {
    let local_map: HashMap<&str, &str> = local
        .iter()
        .filter(|e| syncable(&e.rel))
        .map(|e| (e.rel.as_str(), e.hash.as_str()))
        .collect();
    let remote_map: HashMap<&str, &str> = remote
        .iter()
        .filter(|e| syncable(&e.rel))
        .map(|e| (e.rel.as_str(), e.hash.as_str()))
        .collect();
    let mut keys: BTreeSet<&str> = local_map.keys().copied().collect();
    keys.extend(remote_map.keys().copied());
    keys.extend(base.keys().map(String::as_str).filter(|rel| syncable(rel)));
    let mut result = Plan::default();
    for rel in keys {
        let mine = local_map.get(rel).copied();
        let theirs = remote_map.get(rel).copied();
        let before = base.get(rel).map(String::as_str);
        let rel = rel.to_string();
        match (mine, theirs) {
            (None, None) => {}
            (Some(a), Some(b)) if a == b => result.same.push(rel),
            (Some(a), Some(b)) => {
                if before == Some(a) {
                    result.pull.push(rel);
                } else if before == Some(b) {
                    result.push.push(rel);
                } else {
                    result.conflicts.push(rel);
                }
            }
            (Some(a), None) => {
                if before == Some(a) {
                    result.delete_local.push(rel);
                } else {
                    result.push.push(rel);
                }
            }
            (None, Some(b)) => {
                if before == Some(b) {
                    result.delete_remote.push(rel);
                } else {
                    result.pull.push(rel);
                }
            }
        }
    }
    result
}

pub fn target(root: &Path, rel: &str) -> AppResult<PathBuf> {
    let bad = || invalid("Jalur file tidak valid.", "The file path is invalid.");
    if rel.is_empty()
        || library::is_hidden_rel(rel)
        || rel.split('/').any(|part| part.ends_with(".onetype-tmp"))
        || !syncable(rel)
    {
        return Err(bad());
    }
    let path = library::rel_path(rel).ok_or_else(bad)?;
    if path.as_os_str().is_empty() {
        return Err(bad());
    }
    Ok(root.join(path))
}

pub fn current_hash(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    fs::read(path).ok().map(|data| sha256_hex(&data))
}

pub fn write_file(root: &Path, rel: &str, data: &[u8]) -> AppResult<()> {
    let path = target(root, rel)?;
    if path.is_dir() {
        return Err(invalid(
            "Sudah ada folder dengan nama yang sama.",
            "A folder with the same name already exists.",
        ));
    }
    if path.is_file() && note_extension(rel).is_some() {
        history::capture(root, &path);
    }
    library::write_atomic(&path, data)
}

pub fn delete_file(root: &Path, rel: &str) -> AppResult<()> {
    let path = target(root, rel)?;
    if !path.is_file() {
        return Ok(());
    }
    trash::move_to_trash(root, &path.to_string_lossy())?;
    Ok(())
}

pub fn put_checked(root: &Path, rel: &str, expect: &str, data: &[u8]) -> AppResult<bool> {
    let path = target(root, rel)?;
    let current = current_hash(&path);
    if current.as_deref().unwrap_or("none") != expect {
        return Ok(false);
    }
    write_file(root, rel, data)?;
    Ok(true)
}

pub fn delete_checked(root: &Path, rel: &str, expect: &str) -> AppResult<bool> {
    let path = target(root, rel)?;
    match current_hash(&path) {
        None => Ok(true),
        Some(hash) if hash == expect => {
            delete_file(root, rel)?;
            Ok(true)
        }
        Some(_) => Ok(false),
    }
}

pub fn conflict_copy_rel(root: &Path, rel: &str, device: &str) -> String {
    let (folder, name) = match rel.rsplit_once('/') {
        Some((folder, name)) => (format!("{folder}/"), name.to_string()),
        None => (String::new(), rel.to_string()),
    };
    let (base, ext) = library::split_name(&name);
    let device: String = device
        .chars()
        .filter(|ch| ch.is_alphanumeric() || *ch == ' ' || *ch == '-' || *ch == '_')
        .take(40)
        .collect();
    let device = device.trim();
    let label = if device.is_empty() {
        "perangkat lain"
    } else {
        device
    };
    let mut candidate = format!("{folder}{base} ({label}){ext}");
    let mut attempt = 2;
    while root
        .join(library::rel_path(&candidate).unwrap_or_default())
        .exists()
    {
        candidate = format!("{folder}{base} ({label} {attempt}){ext}");
        attempt += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::temp_root;

    fn entry(rel: &str, hash: &str) -> Entry {
        Entry {
            rel: rel.into(),
            size: 1,
            modified: 1,
            hash: hash.into(),
        }
    }

    #[test]
    fn plans_three_way() {
        let local = vec![
            entry("same.md", "s"),
            entry("mine-changed.md", "m2"),
            entry("theirs-changed.md", "t1"),
            entry("both.md", "b-local"),
            entry("new-local.md", "n"),
            entry("deleted-remote.md", "d"),
            entry("first.md", "f-local"),
        ];
        let remote = vec![
            entry("same.md", "s"),
            entry("mine-changed.md", "m1"),
            entry("theirs-changed.md", "t2"),
            entry("both.md", "b-remote"),
            entry("new-remote.md", "r"),
            entry("deleted-local.md", "x"),
            entry("first.md", "f-remote"),
        ];
        let base: HashMap<String, String> = [
            ("same.md", "s"),
            ("mine-changed.md", "m1"),
            ("theirs-changed.md", "t1"),
            ("both.md", "b0"),
            ("deleted-remote.md", "d"),
            ("deleted-local.md", "x"),
            ("gone.md", "g"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        let plan = plan(&local, &remote, &base);
        assert_eq!(plan.same, vec!["same.md"]);
        assert_eq!(plan.push, vec!["mine-changed.md", "new-local.md"]);
        assert_eq!(plan.pull, vec!["new-remote.md", "theirs-changed.md"]);
        assert_eq!(plan.delete_local, vec!["deleted-remote.md"]);
        assert_eq!(plan.delete_remote, vec!["deleted-local.md"]);
        assert_eq!(plan.conflicts, vec!["both.md", "first.md"]);
    }

    #[test]
    fn only_supported_files_sync() {
        assert!(syncable("Kuliah/catatan.md"));
        assert!(syncable("a.TXT"));
        assert!(syncable("Kuliah/assets/diagram.png"));
        assert!(!syncable("setup.exe"));
        assert!(!syncable("Kuliah/data.zip"));
        assert!(!syncable(".md"));
        let local = vec![entry("app.exe", "e1"), entry("a.md", "a")];
        let remote = vec![entry("tool.exe", "e2"), entry("lib.dll", "d")];
        let base: HashMap<String, String> = [("old.exe", "o"), ("lib.dll", "d")]
            .into_iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        let plan = plan(&local, &remote, &base);
        assert_eq!(plan.push, vec!["a.md"]);
        assert!(
            plan.pull.is_empty() && plan.delete_local.is_empty() && plan.delete_remote.is_empty()
        );
        let root = library::temp_root("sync-filter");
        fs::write(root.join("a.md"), "a").unwrap();
        fs::write(root.join("setup.exe"), "x").unwrap();
        let rels: Vec<String> = manifest(&root, &HashCache::default())
            .into_iter()
            .map(|e| e.rel)
            .collect();
        assert_eq!(rels, vec!["a.md"]);
        assert!(target(&root, "setup.exe").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn edited_after_delete_is_kept() {
        let base: HashMap<String, String> = [("a.md".to_string(), "old".to_string())].into();
        let plan = plan(&[entry("a.md", "new")], &[], &base);
        assert_eq!(plan.push, vec!["a.md"]);
        let plan2 = super::plan(&[], &[entry("a.md", "new")], &base);
        assert_eq!(plan2.pull, vec!["a.md"]);
    }

    #[test]
    fn file_operations() {
        let root = temp_root("peers-sync-files");
        fs::create_dir_all(root.join(".onetype")).unwrap();
        assert!(target(&root, "../x.md").is_err());
        assert!(target(&root, ".onetype/x.md").is_err());
        assert!(target(&root, "").is_err());
        assert!(put_checked(&root, "Kuliah/a.md", "none", b"satu").unwrap());
        assert_eq!(
            fs::read_to_string(root.join("Kuliah/a.md")).unwrap(),
            "satu"
        );
        assert!(!put_checked(&root, "Kuliah/a.md", "none", b"dua").unwrap());
        let hash = sha256_hex(b"satu");
        assert!(put_checked(&root, "Kuliah/a.md", &hash, b"dua").unwrap());
        assert_eq!(
            history::list(&root, &root.join("Kuliah/a.md").to_string_lossy()).len(),
            1
        );
        assert!(!delete_checked(&root, "Kuliah/a.md", &hash).unwrap());
        assert!(delete_checked(&root, "Kuliah/a.md", &sha256_hex(b"dua")).unwrap());
        assert!(!root.join("Kuliah/a.md").exists());
        assert_eq!(trash::list(&root, library::now_ms()).len(), 1);
        fs::write(root.join("b.md"), "x").unwrap();
        assert_eq!(
            conflict_copy_rel(&root, "b.md", "Laptop: Ani"),
            "b (Laptop Ani).md"
        );
        fs::write(root.join("b (Laptop Ani).md"), "x").unwrap();
        assert_eq!(
            conflict_copy_rel(&root, "b.md", "Laptop: Ani"),
            "b (Laptop Ani 2).md"
        );
        let cache = HashCache::default();
        let list = manifest(&root, &cache);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].rel, "b (Laptop Ani).md");
        let mut base = HashMap::new();
        base.insert("b.md".to_string(), "h".to_string());
        save_base(&root, "peer", &base).unwrap();
        assert_eq!(load_base(&root, "peer"), base);
        forget_base(&root, "peer");
        assert!(load_base(&root, "peer").is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
