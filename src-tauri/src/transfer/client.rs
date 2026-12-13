use std::collections::HashSet;
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::{Client, Response, StatusCode};
use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::sync::{mpsc, watch};
use tokio::task::{JoinHandle, JoinSet};

use super::conflict::{self, Conflict};
use super::discovery;
use super::protocol::{
    sanitize_file_name, sanitize_folder, DoneBody, Manifest, MAX_FILES, MAX_FILE_SIZE,
    MAX_TOTAL_SIZE, PROTOCOL_VERSION, TOKEN_HEADER,
};
use super::server::Emit;
use crate::error::{AppError, AppResult};
use crate::i18n::{pick, tr};

const PROBE_TIMEOUT: Duration = Duration::from_secs(4);
const FILE_TIMEOUT: Duration = Duration::from_secs(60);
const MANIFEST_LIMIT: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReceiveState {
    Searching,
    Receiving,
    Completed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveEvent {
    pub session_id: u64,
    pub state: ReceiveState,
    pub sender: Option<String>,
    pub received: usize,
    pub total: usize,
    pub file: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceivedFile {
    pub name: String,
    pub folder: String,
    pub path: String,
    pub original: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveResult {
    pub sender: String,
    pub files: Vec<ReceivedFile>,
    pub identical: Vec<ReceivedFile>,
    pub conflicts: Vec<Conflict>,
}

#[derive(Debug)]
pub struct PendingFile {
    pub id: usize,
    pub root: PathBuf,
    pub folder: String,
    pub original: String,
    pub target: PathBuf,
    pub data: Vec<u8>,
}

#[derive(Debug)]
pub struct Received {
    pub result: ReceiveResult,
    pub pending: Vec<PendingFile>,
}

#[derive(Default)]
struct Collected {
    saved: Vec<ReceivedFile>,
    identical: Vec<ReceivedFile>,
    conflicts: Vec<Conflict>,
    pending: Vec<PendingFile>,
    written: HashSet<PathBuf>,
}

impl Collected {
    fn handled(&self) -> usize {
        self.saved.len() + self.identical.len() + self.conflicts.len()
    }
}

pub struct ReceiveRequest {
    pub session_id: u64,
    pub dir: PathBuf,
    pub code: String,
    pub hosts: Vec<Ipv4Addr>,
    pub port: Option<u16>,
    pub discovery: bool,
    pub search_timeout: Duration,
    pub keep_folders: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ProbeError {
    Unreachable,
    Invalid,
    Closed,
    Busy,
    WrongCode,
}

impl ProbeError {
    fn message(self) -> &'static str {
        match self {
            Self::WrongCode => pick(
                "Kode salah atau sesi pengiriman sudah berakhir.",
                "Wrong code, or the sending session has ended.",
            ),
            Self::Busy => pick(
                "Pengirim sedang terhubung dengan perangkat lain.",
                "The sender is connected to another device.",
            ),
            Self::Closed => pick(
                "Sesi pengiriman sudah ditutup. Minta pengirim membuat kode baru.",
                "The sending session is closed. Ask the sender to create a new code.",
            ),
            Self::Invalid => pick(
                "Perangkat yang ditemukan bukan pengirim OneType yang valid.",
                "The device found is not a valid OneType sender.",
            ),
            Self::Unreachable => pick(
                "Pengirim tidak ditemukan. Pastikan kedua perangkat terhubung ke Wi-Fi atau hotspot yang sama dan layar Kirim masih terbuka.",
                "Sender not found. Make sure both devices are on the same Wi-Fi or hotspot and the Send screen is still open.",
            ),
        }
    }
}

struct Found {
    base: String,
    manifest: Manifest,
}

fn http_client() -> AppResult<Client> {
    Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(3))
        .pool_max_idle_per_host(1)
        .build()
        .map_err(|_| {
            AppError::transfer(pick(
                "Gagal menyiapkan koneksi jaringan.",
                "Failed to prepare the network connection.",
            ))
        })
}

async fn read_limited(mut response: Response, limit: u64) -> Result<Vec<u8>, &'static str> {
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| {
        pick(
            "Koneksi ke pengirim terputus.",
            "The connection to the sender was lost.",
        )
    })? {
        if (data.len() + chunk.len()) as u64 > limit {
            return Err(pick(
                "Data dari pengirim melebihi ukuran yang diumumkan.",
                "The sender sent more data than announced.",
            ));
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

async fn probe(client: Client, addr: SocketAddr, code: String) -> Result<Found, ProbeError> {
    let base = format!("http://{addr}");
    let response = client
        .get(format!("{base}/v1/manifest"))
        .header(TOKEN_HEADER, code)
        .timeout(PROBE_TIMEOUT)
        .send()
        .await
        .map_err(|_| ProbeError::Unreachable)?;
    match response.status() {
        StatusCode::OK => {}
        StatusCode::UNAUTHORIZED => return Err(ProbeError::WrongCode),
        StatusCode::CONFLICT => return Err(ProbeError::Busy),
        StatusCode::GONE => return Err(ProbeError::Closed),
        _ => return Err(ProbeError::Invalid),
    }
    let body = read_limited(response, MANIFEST_LIMIT)
        .await
        .map_err(|_| ProbeError::Invalid)?;
    let manifest: Manifest = serde_json::from_slice(&body).map_err(|_| ProbeError::Invalid)?;
    if manifest.v != PROTOCOL_VERSION {
        return Err(ProbeError::Invalid);
    }
    Ok(Found { base, manifest })
}

fn abort_all(tasks: &[JoinHandle<()>]) {
    for task in tasks {
        task.abort();
    }
}

async fn locate(client: &Client, request: &ReceiveRequest) -> AppResult<Found> {
    let (tx, mut rx) = mpsc::unbounded_channel::<SocketAddr>();
    if let Some(port) = request.port {
        for host in &request.hosts {
            let _ = tx.send(SocketAddr::from((*host, port)));
        }
    }
    let browsers = if request.discovery {
        discovery::spawn_browse(tx.clone())
    } else {
        Vec::new()
    };
    drop(tx);

    let deadline = tokio::time::sleep(request.search_timeout);
    tokio::pin!(deadline);
    let mut seen = HashSet::new();
    let mut probes = JoinSet::new();
    let mut open = true;
    let mut worst: Option<ProbeError> = None;

    let outcome = loop {
        if !open && probes.is_empty() {
            break None;
        }
        tokio::select! {
            candidate = rx.recv(), if open => match candidate {
                Some(addr) => {
                    if seen.insert(addr) {
                        probes.spawn(probe(client.clone(), addr, request.code.clone()));
                    }
                }
                None => open = false,
            },
            joined = probes.join_next(), if !probes.is_empty() => match joined {
                Some(Ok(Ok(found))) => break Some(found),
                Some(Ok(Err(error))) => worst = worst.max(Some(error)),
                _ => {}
            },
            _ = &mut deadline => break None,
        }
    };

    abort_all(&browsers);
    probes.abort_all();
    outcome.ok_or_else(|| AppError::transfer(worst.unwrap_or(ProbeError::Unreachable).message()))
}

fn validate_manifest(manifest: &Manifest) -> AppResult<()> {
    if manifest.files.is_empty() {
        return Err(AppError::transfer(pick(
            "Pengirim tidak menyertakan file apa pun.",
            "The sender did not include any files.",
        )));
    }
    if manifest.files.len() > MAX_FILES {
        return Err(AppError::transfer(tr!(
            "Jumlah file melebihi batas {MAX_FILES} file.",
            "The number of files exceeds the {MAX_FILES}-file limit."
        )));
    }
    let mut total = 0u64;
    for file in &manifest.files {
        if file.size > MAX_FILE_SIZE {
            let name = &file.name;
            return Err(AppError::transfer(tr!(
                "\"{name}\" melebihi batas 10 MB.",
                "\"{name}\" exceeds the 10 MB limit."
            )));
        }
        total += file.size;
    }
    if total > MAX_TOTAL_SIZE {
        return Err(AppError::transfer(pick(
            "Total ukuran file melebihi batas 50 MB.",
            "The total file size exceeds the 50 MB limit.",
        )));
    }
    Ok(())
}

struct Destination {
    dir: PathBuf,
    parts: Vec<String>,
    clean: String,
}

fn destination(root: &Path, folder: &str, original: &str) -> Destination {
    let parts = sanitize_folder(folder);
    let dir = parts
        .iter()
        .fold(root.to_path_buf(), |path, part| path.join(part));
    Destination {
        dir,
        parts,
        clean: sanitize_file_name(original),
    }
}

fn modified_millis(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

pub async fn save_unique(
    root: &Path,
    folder: &str,
    original: &str,
    data: &[u8],
) -> AppResult<ReceivedFile> {
    write_unique(destination(root, folder, original), original, data).await
}

async fn write_unique(target: Destination, original: &str, data: &[u8]) -> AppResult<ReceivedFile> {
    let Destination { dir, parts, clean } = target;
    if !parts.is_empty() {
        tokio::fs::create_dir_all(&dir).await?;
    }
    let (base, ext) = clean.rsplit_once('.').unwrap_or((clean.as_str(), "txt"));
    for attempt in 1..=999u32 {
        let name = if attempt == 1 {
            clean.clone()
        } else {
            format!("{base} {attempt}.{ext}")
        };
        let path = dir.join(&name);
        let mut file = match tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .await
        {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        };
        let written = async {
            file.write_all(data).await?;
            file.flush().await?;
            file.sync_all().await
        }
        .await;
        drop(file);
        if let Err(error) = written {
            let _ = tokio::fs::remove_file(&path).await;
            return Err(error.into());
        }
        return Ok(ReceivedFile {
            name,
            folder: parts.join("/"),
            path: path.to_string_lossy().into_owned(),
            original: original.to_string(),
            size: data.len() as u64,
        });
    }
    Err(AppError::transfer(tr!(
        "Terlalu banyak file bernama \"{clean}\" di folder ini.",
        "Too many files named \"{clean}\" in this folder."
    )))
}

pub async fn replace_file(target: &Path, data: &[u8]) -> AppResult<()> {
    let mut temp = target.as_os_str().to_owned();
    temp.push(".onetype-tmp");
    let temp = PathBuf::from(temp);
    let written = async {
        let mut file = tokio::fs::File::create(&temp).await?;
        file.write_all(data).await?;
        file.flush().await?;
        file.sync_all().await?;
        drop(file);
        tokio::fs::rename(&temp, target).await
    }
    .await;
    if let Err(error) = written {
        let _ = tokio::fs::remove_file(&temp).await;
        return Err(error.into());
    }
    Ok(())
}

async fn store(
    request: &ReceiveRequest,
    folder: &str,
    original: &str,
    data: Vec<u8>,
    collected: &mut Collected,
) -> AppResult<String> {
    let target = destination(&request.dir, folder, original);
    let path = target.dir.join(&target.clean);
    let existing = match tokio::fs::metadata(&path).await {
        Ok(meta) if meta.is_file() => Some(meta),
        _ => None,
    };
    let fresh = existing.is_none() || collected.written.contains(&path);
    let Some(meta) = existing.filter(|_| !fresh) else {
        let stored = write_unique(target, original, &data).await?;
        let name = stored.name.clone();
        collected.written.insert(PathBuf::from(&stored.path));
        collected.saved.push(stored);
        return Ok(name);
    };

    let name = target.clean.clone();
    let folder_rel = target.parts.join("/");
    let path_text = path.to_string_lossy().into_owned();
    let current = if meta.len() <= MAX_FILE_SIZE {
        tokio::fs::read(&path).await.ok()
    } else {
        None
    };
    if current
        .as_deref()
        .is_some_and(|current| conflict::same_content(current, &data))
    {
        collected.identical.push(ReceivedFile {
            name: name.clone(),
            folder: folder_rel,
            path: path_text,
            original: original.to_string(),
            size: meta.len(),
        });
        return Ok(name);
    }

    let changes = match &current {
        Some(current) => {
            conflict::compare(&conflict::normalize(current), &conflict::normalize(&data))
        }
        None => conflict::unavailable(),
    };
    let id = collected.conflicts.len();
    collected.conflicts.push(Conflict {
        id,
        name: name.clone(),
        folder: folder_rel.clone(),
        path: path_text,
        original: original.to_string(),
        existing_size: meta.len(),
        existing_modified: modified_millis(&meta),
        incoming_size: data.len() as u64,
        changes,
    });
    collected.pending.push(PendingFile {
        id,
        root: request.dir.clone(),
        folder: folder.to_string(),
        original: original.to_string(),
        target: path,
        data,
    });
    Ok(name)
}

async fn download(
    client: &Client,
    request: &ReceiveRequest,
    found: &Found,
    emit: &Emit<ReceiveEvent>,
    collected: &mut Collected,
) -> AppResult<()> {
    let total = found.manifest.files.len();
    let sender = Some(found.manifest.sender.clone());
    for file in &found.manifest.files {
        let response = client
            .get(format!("{}/v1/files/{}", found.base, file.id))
            .header(TOKEN_HEADER, &request.code)
            .timeout(FILE_TIMEOUT)
            .send()
            .await
            .map_err(|_| {
                AppError::transfer(pick(
                    "Koneksi ke pengirim terputus.",
                    "The connection to the sender was lost.",
                ))
            })?;
        let name = &file.name;
        if response.status() != StatusCode::OK {
            return Err(AppError::transfer(tr!(
                "Pengirim menolak permintaan file \"{name}\".",
                "The sender refused the request for \"{name}\"."
            )));
        }
        let data = read_limited(response, file.size)
            .await
            .map_err(AppError::transfer)?;
        if data.len() as u64 != file.size {
            return Err(AppError::transfer(tr!(
                "File \"{name}\" tidak diterima lengkap.",
                "\"{name}\" was not received completely."
            )));
        }
        let folder = if request.keep_folders {
            file.folder.as_str()
        } else {
            ""
        };
        let stored = store(request, folder, &file.name, data, collected).await?;
        emit(ReceiveEvent {
            session_id: request.session_id,
            state: ReceiveState::Receiving,
            sender: sender.clone(),
            received: collected.handled(),
            total,
            file: Some(stored),
        });
    }
    Ok(())
}

async fn run(request: &ReceiveRequest, emit: &Emit<ReceiveEvent>) -> AppResult<Received> {
    let client = http_client()?;
    emit(ReceiveEvent {
        session_id: request.session_id,
        state: ReceiveState::Searching,
        sender: None,
        received: 0,
        total: 0,
        file: None,
    });

    let found = locate(&client, request).await?;
    validate_manifest(&found.manifest)?;
    let total = found.manifest.files.len();
    emit(ReceiveEvent {
        session_id: request.session_id,
        state: ReceiveState::Receiving,
        sender: Some(found.manifest.sender.clone()),
        received: 0,
        total,
        file: None,
    });

    let mut collected = Collected::default();
    if let Err(error) = download(&client, request, &found, emit, &mut collected).await {
        if collected.saved.is_empty() {
            return Err(error);
        }
        let count = collected.saved.len();
        return Err(AppError::transfer(tr!(
            "{error} {count} dari {total} file sudah tersimpan.",
            "{error} {count} of {total} files were saved."
        )));
    }

    let _ = client
        .post(format!("{}/v1/done", found.base))
        .header(TOKEN_HEADER, &request.code)
        .timeout(PROBE_TIMEOUT)
        .json(&DoneBody {
            received: collected.handled(),
        })
        .send()
        .await;

    emit(ReceiveEvent {
        session_id: request.session_id,
        state: ReceiveState::Completed,
        sender: Some(found.manifest.sender.clone()),
        received: collected.handled(),
        total,
        file: None,
    });

    Ok(Received {
        result: ReceiveResult {
            sender: found.manifest.sender,
            files: collected.saved,
            identical: collected.identical,
            conflicts: collected.conflicts,
        },
        pending: collected.pending,
    })
}

pub async fn receive(
    request: ReceiveRequest,
    emit: Emit<ReceiveEvent>,
    mut cancel: watch::Receiver<bool>,
) -> AppResult<Received> {
    tokio::select! {
        result = run(&request, &emit) => result,
        _ = cancel.wait_for(|cancelled| *cancelled) => Err(AppError::Cancelled),
    }
}
