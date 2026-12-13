use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::{AppError, AppResult};
use crate::i18n::pick;
use crate::storage::StorageState;
use crate::transfer::conflict::{self, Changes, Resolution};
use crate::transfer::note_extension;

const MAX_COMPARE: u64 = 10 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveConflict {
    pub id: usize,
    pub rel: String,
    pub name: String,
    pub location: String,
    pub target: String,
    pub identical: bool,
    pub existing_size: u64,
    pub existing_modified: u64,
    pub incoming_size: u64,
    pub changes: Changes,
}

#[derive(Debug, Serialize)]
pub struct MovePlan {
    pub conflicts: Vec<MoveConflict>,
}

#[derive(Debug, Deserialize)]
pub struct MoveChoice {
    pub rel: String,
    pub action: Resolution,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct PathChange {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveOutcome {
    pub moved: Vec<PathChange>,
    pub replaced: Vec<String>,
    pub left: Vec<String>,
    pub source_remains: bool,
    pub destination: String,
}

struct Job {
    root: PathBuf,
    source: PathBuf,
    destination: PathBuf,
}

fn invalid(id: &'static str, en: &'static str) -> AppError {
    AppError::invalid(pick(id, en))
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn join_rel(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

fn modified(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

fn prepare(root: &Path, source: &str, target_dir: &str) -> AppResult<Job> {
    let canonical_root = fs::canonicalize(root)?;
    let source_path = PathBuf::from(source);
    let target_path = PathBuf::from(target_dir);
    let canonical_source = fs::canonicalize(&source_path).map_err(|_| {
        invalid(
            "File atau folder yang dipindah tidak ditemukan.",
            "The file or folder being moved was not found.",
        )
    })?;
    let canonical_target = fs::canonicalize(&target_path).map_err(|_| {
        invalid(
            "Folder tujuan tidak ditemukan.",
            "The destination folder was not found.",
        )
    })?;
    if !canonical_source.starts_with(&canonical_root)
        || canonical_source == canonical_root
        || !canonical_target.starts_with(&canonical_root)
        || !canonical_target.is_dir()
    {
        return Err(invalid(
            "Hanya isi folder penyimpanan yang bisa dipindah.",
            "Only items in the storage folder can be moved.",
        ));
    }
    if canonical_source.is_dir() && canonical_target.starts_with(&canonical_source) {
        return Err(invalid(
            "Folder tidak bisa dipindah ke dalam dirinya sendiri.",
            "A folder can't be moved into itself.",
        ));
    }
    let name = source_path
        .file_name()
        .ok_or_else(|| invalid("Nama tidak valid.", "The name is not valid."))?;
    Ok(Job {
        root: canonical_root,
        destination: target_path.join(name),
        source: source_path,
    })
}

fn location(root: &Path, destination: &Path) -> String {
    let Some(parent) = destination.parent() else {
        return String::new();
    };
    let parent = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
    parent
        .strip_prefix(root)
        .map(|rel| {
            rel.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .unwrap_or_default()
}

fn read_small(path: &Path, size: u64) -> Option<Vec<u8>> {
    (size <= MAX_COMPARE).then(|| fs::read(path).ok()).flatten()
}

fn same_note(source: &Path, destination: &Path) -> bool {
    let read = |path: &Path| {
        fs::metadata(path)
            .ok()
            .and_then(|meta| read_small(path, meta.len()))
    };
    match (read(source), read(destination)) {
        (Some(a), Some(b)) => conflict::same_content(&a, &b),
        _ => false,
    }
}

fn compare_files(
    job: &Job,
    source: &Path,
    destination: &Path,
    rel: &str,
    conflicts: &mut Vec<MoveConflict>,
) -> AppResult<()> {
    let existing_meta = fs::metadata(destination)?;
    let incoming_meta = fs::metadata(source)?;
    let existing = read_small(destination, existing_meta.len());
    let incoming = read_small(source, incoming_meta.len());
    let (identical, changes) = match (&existing, &incoming) {
        (Some(existing), Some(incoming)) if conflict::same_content(existing, incoming) => {
            (true, conflict::compare("", ""))
        }
        (Some(existing), Some(incoming)) => (
            false,
            conflict::compare(
                &conflict::normalize(existing),
                &conflict::normalize(incoming),
            ),
        ),
        _ => (false, conflict::unavailable()),
    };
    conflicts.push(MoveConflict {
        id: conflicts.len(),
        rel: rel.to_string(),
        name: destination
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        location: location(&job.root, destination),
        target: text(destination),
        identical,
        existing_size: existing_meta.len(),
        existing_modified: modified(&existing_meta),
        incoming_size: incoming_meta.len(),
        changes,
    });
    Ok(())
}

fn collect(
    job: &Job,
    source: &Path,
    destination: &Path,
    rel: &str,
    conflicts: &mut Vec<MoveConflict>,
) -> AppResult<()> {
    if !destination.exists() {
        return Ok(());
    }
    if source.is_dir() {
        if !destination.is_dir() {
            return Ok(());
        }
        let mut entries: Vec<_> = fs::read_dir(source)?.filter_map(Result::ok).collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let name = entry.file_name();
            let child_rel = join_rel(rel, &name.to_string_lossy());
            collect(
                job,
                &entry.path(),
                &destination.join(&name),
                &child_rel,
                conflicts,
            )?;
        }
        return Ok(());
    }
    let is_note =
        note_extension(&source.file_name().unwrap_or_default().to_string_lossy()).is_some();
    if is_note && destination.is_file() {
        compare_files(job, source, destination, rel, conflicts)?;
    }
    Ok(())
}

pub fn plan(root: &Path, source: &str, target_dir: &str) -> AppResult<MovePlan> {
    let job = prepare(root, source, target_dir)?;
    let mut conflicts = Vec::new();
    let rel = job
        .source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    collect(&job, &job.source, &job.destination, &rel, &mut conflicts)?;
    Ok(MovePlan { conflicts })
}

fn unique_path(destination: &Path) -> AppResult<PathBuf> {
    let dir = destination.parent().unwrap_or(Path::new(""));
    let name = destination
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (base, ext) = match name.rsplit_once('.') {
        Some((base, ext)) if !base.is_empty() => (base.to_string(), format!(".{ext}")),
        _ => (name.clone(), String::new()),
    };
    for attempt in 2..=999u32 {
        let candidate = dir.join(format!("{base} {attempt}{ext}"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(invalid(
        "Terlalu banyak file dengan nama yang sama di folder tujuan.",
        "Too many files with the same name in the destination folder.",
    ))
}

fn apply_entry(
    source: &Path,
    destination: &Path,
    rel: &str,
    choices: &[MoveChoice],
    outcome: &mut MoveOutcome,
) -> AppResult<()> {
    if !destination.exists() {
        fs::rename(source, destination)?;
        outcome.moved.push(PathChange {
            from: text(source),
            to: text(destination),
        });
        return Ok(());
    }
    if source.is_dir() {
        if !destination.is_dir() {
            outcome.left.push(rel.to_string());
            return Ok(());
        }
        let mut entries: Vec<_> = fs::read_dir(source)?.filter_map(Result::ok).collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let name = entry.file_name();
            let child_rel = join_rel(rel, &name.to_string_lossy());
            apply_entry(
                &entry.path(),
                &destination.join(&name),
                &child_rel,
                choices,
                outcome,
            )?;
        }
        if fs::read_dir(source)?.next().is_none() {
            fs::remove_dir(source)?;
        }
        return Ok(());
    }
    if !destination.is_file() {
        outcome.left.push(rel.to_string());
        return Ok(());
    }
    let is_note =
        note_extension(&source.file_name().unwrap_or_default().to_string_lossy()).is_some();
    if !is_note {
        let same = match (fs::read(source), fs::read(destination)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
        if same {
            fs::remove_file(source)?;
            outcome.moved.push(PathChange {
                from: text(source),
                to: text(destination),
            });
        } else {
            outcome.left.push(rel.to_string());
        }
        return Ok(());
    }
    let action = choices
        .iter()
        .find(|choice| choice.rel == rel)
        .map(|choice| choice.action)
        .unwrap_or(Resolution::Skip);
    match action {
        Resolution::Skip => outcome.left.push(rel.to_string()),
        Resolution::Replace => {
            if same_note(source, destination) {
                fs::remove_file(source)?;
            } else {
                fs::rename(source, destination)?;
                outcome.replaced.push(text(destination));
            }
            outcome.moved.push(PathChange {
                from: text(source),
                to: text(destination),
            });
        }
        Resolution::KeepBoth => {
            let target = unique_path(destination)?;
            fs::rename(source, &target)?;
            outcome.moved.push(PathChange {
                from: text(source),
                to: text(&target),
            });
        }
    }
    Ok(())
}

pub fn apply(
    root: &Path,
    source: &str,
    target_dir: &str,
    choices: &[MoveChoice],
) -> AppResult<MoveOutcome> {
    let job = prepare(root, source, target_dir)?;
    let mut outcome = MoveOutcome {
        destination: text(&job.destination),
        ..MoveOutcome::default()
    };
    let rel = job
        .source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = job.destination.parent().unwrap_or(&job.root).to_path_buf();
    for choice in choices {
        if choice.action == Resolution::Replace {
            if let Some(path) = crate::library::rel_path(&choice.rel) {
                crate::history::capture(&job.root, &base.join(path));
            }
        }
    }
    apply_entry(&job.source, &job.destination, &rel, choices, &mut outcome)?;
    outcome.source_remains = job.source.exists();
    Ok(outcome)
}

fn storage_root(storage: &StorageState) -> AppResult<PathBuf> {
    storage.current().ok_or_else(|| {
        invalid(
            "Folder penyimpanan belum dipilih.",
            "No storage folder has been chosen yet.",
        )
    })
}

#[tauri::command]
pub async fn move_check(
    storage: State<'_, StorageState>,
    source: String,
    target_dir: String,
) -> AppResult<MovePlan> {
    let root = storage_root(&storage)?;
    tauri::async_runtime::spawn_blocking(move || plan(&root, &source, &target_dir))
        .await
        .map_err(|_| {
            AppError::invalid(pick("Gagal memeriksa file.", "Failed to check the files."))
        })?
}

#[tauri::command]
pub async fn move_apply(
    storage: State<'_, StorageState>,
    source: String,
    target_dir: String,
    choices: Vec<MoveChoice>,
) -> AppResult<MoveOutcome> {
    let root = storage_root(&storage)?;
    tauri::async_runtime::spawn_blocking(move || apply(&root, &source, &target_dir, &choices))
        .await
        .map_err(|_| {
            AppError::invalid(pick("Gagal memindahkan file.", "Failed to move the files."))
        })?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "onetype-move-{label}-{}-{}",
            std::process::id(),
            rand::random::<u32>()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, body: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    fn choice(rel: &str, action: Resolution) -> MoveChoice {
        MoveChoice {
            rel: rel.to_string(),
            action,
        }
    }

    #[test]
    fn single_note_conflicts() {
        let root = temp_root("note");
        write(&root.join("A").join("Rapat.md"), "Hari: Senin\n");
        write(&root.join("B").join("Rapat.md"), "Hari: Selasa\n");
        write(&root.join("A").join("Sama.md"), "isi\r\n");
        write(&root.join("B").join("Sama.md"), "isi\n");
        let source = text(&root.join("A").join("Rapat.md"));
        let target = text(&root.join("B"));

        let plan = plan(&root, &source, &target).unwrap();
        assert_eq!(plan.conflicts.len(), 1);
        let item = &plan.conflicts[0];
        assert_eq!(
            (item.rel.as_str(), item.location.as_str()),
            ("Rapat.md", "B")
        );
        assert!(!item.identical);
        assert_eq!((item.changes.added, item.changes.removed), (1, 1));

        let same = plan_for(&root, "A/Sama.md", "B");
        assert!(same.conflicts[0].identical);

        let skipped = apply(&root, &source, &target, &[]).unwrap();
        assert_eq!(skipped.left, ["Rapat.md"]);
        assert!(skipped.source_remains);

        let copy = apply(
            &root,
            &source,
            &target,
            &[choice("Rapat.md", Resolution::KeepBoth)],
        )
        .unwrap();
        assert_eq!(copy.moved[0].to, text(&root.join("B").join("Rapat 2.md")));
        assert!(!copy.source_remains);
        assert_eq!(
            fs::read_to_string(root.join("B").join("Rapat.md")).unwrap(),
            "Hari: Selasa\n"
        );

        let replaced = apply(
            &root,
            &text(&root.join("A").join("Sama.md")),
            &target,
            &[choice("Sama.md", Resolution::Replace)],
        )
        .unwrap();
        assert!(replaced.replaced.is_empty());
        assert!(!root.join("A").join("Sama.md").exists());
        assert_eq!(
            fs::read_to_string(root.join("B").join("Sama.md")).unwrap(),
            "isi\n"
        );

        write(&root.join("A").join("Rapat.md"), "Hari: Rabu\n");
        let over = apply(
            &root,
            &text(&root.join("A").join("Rapat.md")),
            &target,
            &[choice("Rapat.md", Resolution::Replace)],
        )
        .unwrap();
        assert_eq!(over.replaced, [text(&root.join("B").join("Rapat.md"))]);
        assert_eq!(
            fs::read_to_string(root.join("B").join("Rapat.md")).unwrap(),
            "Hari: Rabu\n"
        );
        fs::remove_dir_all(root).ok();
    }

    fn plan_for(root: &Path, source: &str, target: &str) -> MovePlan {
        let source = source
            .split('/')
            .fold(root.to_path_buf(), |p, part| p.join(part));
        let target = target
            .split('/')
            .fold(root.to_path_buf(), |p, part| p.join(part));
        plan(root, &text(&source), &text(&target)).unwrap()
    }

    #[test]
    fn merges_folders() {
        let root = temp_root("merge");
        write(
            &root.join("Kuliah").join("Semester 3").join("DB.md"),
            "baru\n",
        );
        write(
            &root.join("Kuliah").join("Semester 3").join("Sama.md"),
            "x\n",
        );
        write(
            &root.join("Kuliah").join("Semester 3").join("gambar.png"),
            "png-a",
        );
        write(&root.join("Kuliah").join("Baru").join("Ide.md"), "ide\n");
        write(&root.join("Kuliah").join("Catatan.txt"), "lain\n");
        write(
            &root
                .join("Arsip")
                .join("Kuliah")
                .join("Semester 3")
                .join("DB.md"),
            "lama\n",
        );
        write(
            &root
                .join("Arsip")
                .join("Kuliah")
                .join("Semester 3")
                .join("Sama.md"),
            "x\n",
        );
        write(
            &root
                .join("Arsip")
                .join("Kuliah")
                .join("Semester 3")
                .join("gambar.png"),
            "png-b",
        );
        let source = text(&root.join("Kuliah"));
        let target = text(&root.join("Arsip"));

        let plan = plan(&root, &source, &target).unwrap();
        let rels: Vec<_> = plan
            .conflicts
            .iter()
            .map(|c| (c.rel.as_str(), c.location.as_str(), c.identical))
            .collect();
        assert_eq!(
            rels,
            [
                ("Kuliah/Semester 3/DB.md", "Arsip/Kuliah/Semester 3", false),
                ("Kuliah/Semester 3/Sama.md", "Arsip/Kuliah/Semester 3", true)
            ]
        );

        let outcome = apply(
            &root,
            &source,
            &target,
            &[
                choice("Kuliah/Semester 3/DB.md", Resolution::Skip),
                choice("Kuliah/Semester 3/Sama.md", Resolution::Replace),
            ],
        )
        .unwrap();
        let dest = root.join("Arsip").join("Kuliah");
        assert_eq!(
            fs::read_to_string(dest.join("Baru").join("Ide.md")).unwrap(),
            "ide\n"
        );
        assert_eq!(
            fs::read_to_string(dest.join("Catatan.txt")).unwrap(),
            "lain\n"
        );
        assert_eq!(
            fs::read_to_string(dest.join("Semester 3").join("DB.md")).unwrap(),
            "lama\n"
        );
        assert_eq!(
            outcome.left,
            ["Kuliah/Semester 3/DB.md", "Kuliah/Semester 3/gambar.png"]
        );
        assert!(outcome.source_remains);
        assert!(root
            .join("Kuliah")
            .join("Semester 3")
            .join("DB.md")
            .exists());
        assert!(root
            .join("Kuliah")
            .join("Semester 3")
            .join("gambar.png")
            .exists());
        assert!(!root
            .join("Kuliah")
            .join("Semester 3")
            .join("Sama.md")
            .exists());
        assert!(!root.join("Kuliah").join("Baru").exists());
        assert!(outcome.moved.contains(&PathChange {
            from: text(&root.join("Kuliah").join("Baru")),
            to: text(&dest.join("Baru")),
        }));
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn rejects_moves_outside_storage_or_into_self() {
        let root = temp_root("guard");
        write(&root.join("A").join("B").join("x.md"), "x");
        let outside = temp_root("outside");
        assert!(plan(
            &root,
            &text(&root.join("A")),
            &text(&root.join("A").join("B"))
        )
        .is_err());
        assert!(plan(&root, &text(&root.join("A")), &text(&outside)).is_err());
        assert!(plan(&root, &text(&root), &text(&root.join("A"))).is_err());
        fs::remove_dir_all(root).ok();
        fs::remove_dir_all(outside).ok();
    }
}
