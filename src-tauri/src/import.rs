use crate::error::AppResult;

#[cfg(any(target_os = "android", test))]
mod mover {
    use std::fs;
    use std::io;
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    use crate::error::AppResult;

    const MAX_SUFFIX: u32 = 9999;

    fn split_markdown(name: &str) -> Option<(&str, &str)> {
        let (stem, ext) = name.rsplit_once('.')?;
        (!stem.is_empty() && ext.eq_ignore_ascii_case("md")).then_some((stem, ext))
    }

    fn is_taken(path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    fn copy_new(source: &Path, destination: &Path) -> io::Result<()> {
        let mut input = fs::File::open(source)?;
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)?;
        let copied = io::copy(&mut input, &mut output).and_then(|_| output.sync_all());
        drop(output);
        if copied.is_err() {
            let _ = fs::remove_file(destination);
        }
        copied
    }

    fn move_file(source: &Path, destination: &Path) -> io::Result<()> {
        if fs::rename(source, destination).is_ok() {
            return Ok(());
        }
        copy_new(source, destination)?;
        if let Err(error) = fs::remove_file(source) {
            let _ = fs::remove_file(destination);
            return Err(error);
        }
        Ok(())
    }

    fn move_unique(source: &Path, target: &Path, name: &str) -> io::Result<String> {
        let (stem, ext) = split_markdown(name)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "bukan file .md"))?;
        for attempt in 0..=MAX_SUFFIX {
            let candidate = if attempt == 0 {
                name.to_string()
            } else {
                format!("{stem} ({attempt}).{ext}")
            };
            let destination = target.join(&candidate);
            if is_taken(&destination) {
                continue;
            }
            return match move_file(source, &destination) {
                Ok(()) => Ok(candidate),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => Err(error),
            };
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "terlalu banyak file bernama sama",
        ))
    }

    pub fn import_markdown(
        source: &Path,
        target: &Path,
        settle: Duration,
    ) -> AppResult<Vec<String>> {
        let Ok(source_real) = fs::canonicalize(source) else {
            return Ok(Vec::new());
        };
        let target_real = fs::canonicalize(target)?;
        if source_real == target_real {
            return Ok(Vec::new());
        }

        let now = SystemTime::now();
        let mut candidates: Vec<String> = fs::read_dir(source)?
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                if name.starts_with('.') || split_markdown(&name).is_none() {
                    return None;
                }
                let modified = entry.metadata().ok()?.modified().ok()?;
                let settled = now
                    .duration_since(modified)
                    .map(|age| age >= settle)
                    .unwrap_or(false);
                settled.then_some(name)
            })
            .collect();
        candidates.sort();

        Ok(candidates
            .into_iter()
            .filter_map(|name| move_unique(&source.join(&name), target, &name).ok())
            .collect())
    }
}

#[cfg(target_os = "android")]
mod android {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use tauri::State;

    use super::mover::import_markdown;
    use crate::error::{AppError, AppResult};
    use crate::i18n::pick;
    use crate::storage::StorageState;

    const DOWNLOAD_DIR: &str = "/storage/emulated/0/Download";
    const SETTLE_TIME: Duration = Duration::from_secs(3);
    static RUNNING: AtomicBool = AtomicBool::new(false);

    struct RunGuard;

    impl Drop for RunGuard {
        fn drop(&mut self) {
            RUNNING.store(false, Ordering::Release);
        }
    }

    pub async fn run(storage: State<'_, StorageState>) -> AppResult<Vec<String>> {
        let target = storage.current().ok_or_else(|| {
            AppError::invalid(pick(
                "Folder penyimpanan belum dipilih.",
                "No storage folder has been chosen yet.",
            ))
        })?;
        if RUNNING.swap(true, Ordering::AcqRel) {
            return Ok(Vec::new());
        }
        let guard = RunGuard;
        let source = PathBuf::from(DOWNLOAD_DIR);
        let result = tauri::async_runtime::spawn_blocking(move || {
            let _guard = guard;
            import_markdown(&source, &target, SETTLE_TIME)
        })
        .await
        .map_err(|_| {
            AppError::invalid(pick(
                "Gagal memindai folder Download.",
                "Failed to scan the Download folder.",
            ))
        })?;
        result
    }
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn import_md_from_downloads(
    storage: tauri::State<'_, crate::storage::StorageState>,
) -> AppResult<Vec<String>> {
    android::run(storage).await
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub async fn import_md_from_downloads() -> AppResult<Vec<String>> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Duration;

    use super::mover::import_markdown;

    fn dirs(label: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let base =
            std::env::temp_dir().join(format!("onetype-import-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let source = base.join("Download");
        let target = base.join("Catatan");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&target).unwrap();
        (source, target)
    }

    #[test]
    fn moves_markdown_without_overwriting() {
        let (source, target) = dirs("move");
        fs::write(source.join("catatan.md"), "baru").unwrap();
        fs::write(source.join("Resep.MD"), "resep").unwrap();
        fs::write(source.join("foto.jpg"), "x").unwrap();
        fs::write(source.join("teks.txt"), "x").unwrap();
        fs::write(source.join(".pending-1-draft.md"), "x").unwrap();
        fs::create_dir_all(source.join("folder.md")).unwrap();
        fs::write(target.join("catatan.md"), "lama").unwrap();
        fs::write(target.join("catatan (1).md"), "lama 1").unwrap();

        let imported = import_markdown(&source, &target, Duration::ZERO).unwrap();

        assert_eq!(imported, ["Resep.MD", "catatan (2).md"]);
        assert_eq!(
            fs::read_to_string(target.join("catatan.md")).unwrap(),
            "lama"
        );
        assert_eq!(
            fs::read_to_string(target.join("catatan (1).md")).unwrap(),
            "lama 1"
        );
        assert_eq!(
            fs::read_to_string(target.join("catatan (2).md")).unwrap(),
            "baru"
        );
        assert_eq!(
            fs::read_to_string(target.join("Resep.MD")).unwrap(),
            "resep"
        );
        assert!(!source.join("catatan.md").exists());
        assert!(source.join("foto.jpg").exists());
        assert!(source.join("teks.txt").exists());
        assert!(source.join(".pending-1-draft.md").exists());
        assert!(source.join("folder.md").is_dir());
        fs::remove_dir_all(source.parent().unwrap()).unwrap();
    }

    #[test]
    fn skips_fresh_files_and_same_folder() {
        let (source, target) = dirs("skip");
        fs::write(source.join("masih-diunduh.md"), "x").unwrap();
        assert!(import_markdown(&source, &target, Duration::from_secs(60))
            .unwrap()
            .is_empty());
        assert!(source.join("masih-diunduh.md").exists());
        assert!(import_markdown(&source, &source, Duration::ZERO)
            .unwrap()
            .is_empty());
        assert!(
            import_markdown(&source.join("tidak-ada"), &target, Duration::ZERO)
                .unwrap()
                .is_empty()
        );
        fs::remove_dir_all(source.parent().unwrap()).unwrap();
    }
}
