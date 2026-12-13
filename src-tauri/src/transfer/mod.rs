mod client;
pub(crate) mod conflict;
mod discovery;
pub(crate) mod network;
pub(crate) mod protocol;
mod server;

use std::collections::HashSet;
use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::watch;

use crate::error::{AppError, AppResult};
use crate::i18n::{pick, tr};
use crate::storage::StorageState;
use client::{PendingFile, ReceiveEvent, ReceiveRequest, ReceiveResult, ReceivedFile};
use conflict::Resolution;
use discovery::Advertiser;
use protocol::{
    normalize_code, sanitize_device_name, ManifestFile, MAX_FILES, MAX_FILE_SIZE, MAX_TOTAL_SIZE,
};
pub(crate) use server::OutgoingFile;
use server::{SendConfig, SendEvent, StopReason};

pub(crate) use protocol::note_extension;

const SEND_TTL: Duration = Duration::from_secs(10 * 60);
const SEARCH_TIMEOUT: Duration = Duration::from_secs(12);
pub const SEND_EVENT: &str = "transfer:send";
pub const RECEIVE_EVENT: &str = "transfer:receive";

struct SendSlot {
    id: u64,
    stop: watch::Sender<Option<StopReason>>,
}

struct ReceiveSlot {
    id: u64,
    cancel: watch::Sender<bool>,
}

#[derive(Default)]
pub struct TransferState {
    send: Mutex<Option<SendSlot>>,
    receive: Mutex<Option<ReceiveSlot>>,
    pending: Mutex<Vec<PendingFile>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl TransferState {
    fn stop_send(&self) {
        if let Some(slot) = lock(&self.send).take() {
            slot.stop.send_replace(Some(StopReason::Cancelled));
        }
    }

    fn cancel_receive(&self) {
        if let Some(slot) = lock(&self.receive).take() {
            slot.cancel.send_replace(true);
        }
    }

    fn clear_send(&self, id: u64) {
        let mut slot = lock(&self.send);
        if slot.as_ref().is_some_and(|s| s.id == id) {
            *slot = None;
        }
    }

    fn clear_receive(&self, id: u64) {
        let mut slot = lock(&self.receive);
        if slot.as_ref().is_some_and(|s| s.id == id) {
            *slot = None;
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendInfo {
    session_id: u64,
    code: String,
    port: u16,
    ip: String,
    ips: Vec<String>,
    device: String,
    expires_at: u64,
    files: Vec<ManifestFile>,
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

pub(crate) fn default_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "OneType".to_string())
}

fn active_dir(storage: &StorageState) -> AppResult<PathBuf> {
    storage.current().ok_or_else(|| {
        AppError::invalid(pick(
            "Folder penyimpanan belum dipilih.",
            "No storage folder has been chosen yet.",
        ))
    })
}

fn target_dir(root: &Path, folder: Option<&str>) -> AppResult<PathBuf> {
    let mut target = root.to_path_buf();
    for part in folder
        .unwrap_or_default()
        .split('/')
        .filter(|p| !p.is_empty())
    {
        if matches!(part, "." | "..") || part.contains(['\\', ':']) || part.starts_with('.') {
            return Err(AppError::invalid(pick(
                "Folder tujuan tidak valid.",
                "The destination folder is not valid.",
            )));
        }
        target.push(part);
    }
    let canonical_root = fs::canonicalize(root)?;
    let canonical = fs::canonicalize(&target).map_err(|_| {
        AppError::invalid(pick(
            "Folder tujuan tidak ditemukan.",
            "The destination folder was not found.",
        ))
    })?;
    if !canonical.starts_with(&canonical_root) || !canonical.is_dir() {
        return Err(AppError::invalid(pick(
            "Folder tujuan tidak valid.",
            "The destination folder is not valid.",
        )));
    }
    Ok(target)
}

pub(crate) fn load_outgoing(dir: &Path, paths: &[String]) -> AppResult<Vec<OutgoingFile>> {
    if paths.is_empty() {
        return Err(AppError::invalid(pick(
            "Pilih minimal satu file untuk dikirim.",
            "Choose at least one file to send.",
        )));
    }
    if paths.len() > MAX_FILES {
        return Err(AppError::invalid(tr!(
            "Maksimal {MAX_FILES} file dalam sekali kirim.",
            "You can send at most {MAX_FILES} files at once."
        )));
    }
    let root = fs::canonicalize(dir)?;
    let mut seen = HashSet::new();
    let mut total = 0u64;
    let mut files = Vec::new();
    for raw in paths {
        let path = fs::canonicalize(raw)?;
        if !path.starts_with(&root) || path == root {
            return Err(AppError::invalid(pick(
                "Hanya file di folder penyimpanan aktif yang bisa dikirim.",
                "Only files in the active storage folder can be sent.",
            )));
        }
        if !seen.insert(path.clone()) {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if note_extension(&name).is_none() {
            return Err(AppError::invalid(pick(
                "Hanya file .md dan .txt yang bisa dikirim.",
                "Only .md and .txt files can be sent.",
            )));
        }
        let meta = fs::metadata(&path)?;
        if !meta.is_file() {
            return Err(AppError::invalid(tr!(
                "\"{name}\" bukan file.",
                "\"{name}\" is not a file."
            )));
        }
        if meta.len() > MAX_FILE_SIZE {
            return Err(AppError::invalid(tr!(
                "\"{name}\" melebihi batas 10 MB per file.",
                "\"{name}\" exceeds the 10 MB per-file limit."
            )));
        }
        total += meta.len();
        if total > MAX_TOTAL_SIZE {
            return Err(AppError::invalid(pick(
                "Total ukuran file melebihi batas 50 MB.",
                "The total file size exceeds the 50 MB limit.",
            )));
        }
        let folder = path
            .parent()
            .and_then(|parent| parent.strip_prefix(&root).ok())
            .map(|relative| {
                relative
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .unwrap_or_default();
        files.push(OutgoingFile {
            name,
            folder,
            data: Bytes::from(fs::read(&path)?),
        });
    }
    Ok(files)
}

#[tauri::command]
pub async fn transfer_start_send(
    app: AppHandle,
    state: State<'_, TransferState>,
    storage: State<'_, StorageState>,
    paths: Vec<String>,
    device_name: Option<String>,
) -> AppResult<SendInfo> {
    let dir = active_dir(&storage)?;
    let files = tauri::async_runtime::spawn_blocking(move || load_outgoing(&dir, &paths))
        .await
        .map_err(|_| {
            AppError::transfer(pick(
                "Gagal membaca file yang akan dikirim.",
                "Failed to read the files to send.",
            ))
        })??;

    let ips: Vec<Ipv4Addr> = network::local_addrs().into_iter().map(|a| a.ip).collect();
    let Some(primary) = ips.first().copied() else {
        return Err(AppError::transfer(pick(
            "Perangkat belum terhubung ke jaringan lokal. Sambungkan ke Wi-Fi atau aktifkan hotspot.",
            "This device is not connected to a local network. Connect to Wi-Fi or turn on a hotspot.",
        )));
    };

    state.stop_send();

    let session_id = rand::random::<u64>() >> 11;
    let code = protocol::generate_code();
    let device = sanitize_device_name(&device_name.unwrap_or_else(default_device_name));
    let manifest_files: Vec<ManifestFile> = files
        .iter()
        .enumerate()
        .map(|(id, file)| ManifestFile {
            id,
            name: file.name.clone(),
            folder: file.folder.clone(),
            size: file.data.len() as u64,
        })
        .collect();

    let emitter = app.clone();
    let running = server::start(
        SendConfig {
            session_id,
            token: code.clone(),
            device: device.clone(),
            files,
            ttl: SEND_TTL,
        },
        Arc::new(move |event: SendEvent| {
            let _ = emitter.emit(SEND_EVENT, event);
        }),
    )
    .await?;

    let advertiser = Advertiser::start(session_id, running.port, &device, &ips).await;
    *lock(&state.send) = Some(SendSlot {
        id: session_id,
        stop: running.stop.clone(),
    });

    let handle = app.clone();
    let done = running.done;
    tauri::async_runtime::spawn(async move {
        let _ = done.await;
        advertiser.stop();
        handle.state::<TransferState>().clear_send(session_id);
    });

    Ok(SendInfo {
        session_id,
        code,
        port: running.port,
        ip: primary.to_string(),
        ips: ips.iter().map(ToString::to_string).collect(),
        device,
        expires_at: now_millis() + SEND_TTL.as_millis() as u64,
        files: manifest_files,
    })
}

#[tauri::command]
pub fn transfer_stop_send(state: State<'_, TransferState>) {
    state.stop_send();
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn transfer_receive(
    app: AppHandle,
    state: State<'_, TransferState>,
    storage: State<'_, StorageState>,
    code: String,
    hosts: Option<Vec<String>>,
    port: Option<u16>,
    folder: Option<String>,
    keep_folders: Option<bool>,
) -> AppResult<ReceiveResult> {
    let dir = target_dir(&active_dir(&storage)?, folder.as_deref())?;
    let code = normalize_code(&code).ok_or_else(|| {
        AppError::invalid(pick(
            "Kode harus berupa 6 digit angka.",
            "The code must be 6 digits.",
        ))
    })?;
    let local = network::local_addrs();
    let mut hosts: Vec<Ipv4Addr> = hosts
        .unwrap_or_default()
        .iter()
        .filter_map(|host| host.trim().parse::<Ipv4Addr>().ok())
        .filter(|ip| network::is_local_peer((*ip).into(), &local))
        .collect();
    hosts.dedup();

    state.cancel_receive();
    lock(&state.pending).clear();
    let session_id = rand::random::<u64>() >> 11;
    let (cancel, cancel_rx) = watch::channel(false);
    *lock(&state.receive) = Some(ReceiveSlot {
        id: session_id,
        cancel,
    });

    let emitter = app.clone();
    let result = client::receive(
        ReceiveRequest {
            session_id,
            dir,
            code,
            hosts,
            port: port.filter(|p| *p != 0),
            discovery: true,
            search_timeout: SEARCH_TIMEOUT,
            keep_folders: keep_folders.unwrap_or(true),
        },
        Arc::new(move |event: ReceiveEvent| {
            let _ = emitter.emit(RECEIVE_EVENT, event);
        }),
        cancel_rx,
    )
    .await;

    state.clear_receive(session_id);
    let received = result?;
    *lock(&state.pending) = received.pending;
    Ok(received.result)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    id: usize,
    action: Resolution,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolved {
    id: usize,
    action: Resolution,
    file: Option<ReceivedFile>,
    error: Option<String>,
}

async fn apply(pending: PendingFile, action: Resolution) -> AppResult<Option<ReceivedFile>> {
    match action {
        Resolution::Skip => Ok(None),
        Resolution::KeepBoth => client::save_unique(
            &pending.root,
            &pending.folder,
            &pending.original,
            &pending.data,
        )
        .await
        .map(Some),
        Resolution::Replace => {
            client::replace_file(&pending.target, &pending.data).await?;
            let name = pending
                .target
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok(Some(ReceivedFile {
                name,
                folder: protocol::sanitize_folder(&pending.folder).join("/"),
                path: pending.target.to_string_lossy().into_owned(),
                original: pending.original,
                size: pending.data.len() as u64,
            }))
        }
    }
}

pub async fn resolve_pending(pending: Vec<PendingFile>, choices: &[Choice]) -> Vec<Resolved> {
    let mut resolved = Vec::new();
    for file in pending {
        let id = file.id;
        let action = choices
            .iter()
            .find(|choice| choice.id == id)
            .map(|choice| choice.action)
            .unwrap_or(Resolution::Skip);
        let (file, error) = match apply(file, action).await {
            Ok(file) => (file, None),
            Err(error) => (None, Some(error.to_string())),
        };
        resolved.push(Resolved {
            id,
            action,
            file,
            error,
        });
    }
    resolved
}

#[tauri::command]
pub async fn transfer_resolve(
    state: State<'_, TransferState>,
    storage: State<'_, StorageState>,
    choices: Vec<Choice>,
) -> AppResult<Vec<Resolved>> {
    let pending = std::mem::take(&mut *lock(&state.pending));
    if let Some(root) = storage.current() {
        let targets: Vec<PathBuf> = pending
            .iter()
            .filter(|file| {
                choices
                    .iter()
                    .any(|choice| choice.id == file.id && choice.action == Resolution::Replace)
            })
            .map(|file| file.target.clone())
            .collect();
        let _ = crate::library::blocking(move || {
            for target in targets {
                crate::history::capture(&root, &target);
            }
            Ok(())
        })
        .await;
    }
    Ok(resolve_pending(pending, &choices).await)
}

#[tauri::command]
pub fn transfer_discard_pending(state: State<'_, TransferState>) {
    lock(&state.pending).clear();
}

#[tauri::command]
pub fn transfer_cancel_receive(state: State<'_, TransferState>) {
    state.cancel_receive();
}

#[cfg(test)]
mod tests;
