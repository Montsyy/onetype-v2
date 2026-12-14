mod auth;
mod client;
mod discovery;
mod server;
mod store;
mod sync;

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::error::{AppError, AppResult};
use crate::i18n::pick;
use crate::library::{self, now_ms};
use crate::storage::StorageState;
use crate::transfer::conflict::{self, Conflict, Resolution};
use crate::transfer::protocol::{sanitize_device_name, sanitize_file_name};
use crate::transfer::{default_device_name, load_outgoing, note_extension};
use auth::{hex, mac, mac_matches, random_hex, sha256_hex, unhex};
use client::{encode, Peer};
use server::{Hello, PairFinish, PairReply, PairStart};
use store::{store_path, DeviceView, PeerStore, TrustedDevice};
use sync::{Entry, HashCache, Plan};

pub const PROTOCOL: u32 = 2;
pub const PEER_PORT: u16 = 47232;
pub const PEER_DISCOVERY_PORT: u16 = 47233;
pub const SERVICE_TYPE: &str = "_onetype-peer._tcp.local.";
pub const INBOX_EVENT: &str = "peers:inbox";
pub const CHANGED_EVENT: &str = "peers:changed";
pub const PAIR_EVENT: &str = "peers:paired";
pub const UNPAIR_EVENT: &str = "peers:unpaired";
const PAIR_TTL_MS: u64 = 3 * 60 * 1000;
const PAIR_ATTEMPTS: u32 = 5;
const MAX_INBOX_FILE: usize = 10 * 1024 * 1024;
const NONCE_TTL_MS: u64 = 2 * auth::MAX_SKEW_MS;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InboxEvent {
    pub from: String,
    pub name: String,
    pub status: String,
}

struct Pairing {
    code: String,
    expires: u64,
    attempts: u32,
    staged: Option<(String, String, Vec<u8>, SocketAddr)>,
}

struct Service {
    port: u16,
    stop: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
    mdns: Option<discovery::Registration>,
}

struct PendingPlan {
    peer: String,
    plan: Plan,
    local: HashMap<String, String>,
    remote: HashMap<String, String>,
    conflicts: Vec<(String, Vec<u8>)>,
}

#[derive(Default)]
pub struct Inner {
    app: OnceLock<AppHandle>,
    path: Mutex<Option<PathBuf>>,
    store: Mutex<PeerStore>,
    name: Mutex<String>,
    service: Mutex<Option<Service>>,
    pairing: Mutex<Option<Pairing>>,
    nonces: Mutex<HashMap<String, u64>>,
    plans: Mutex<HashMap<String, PendingPlan>>,
    pub cache: HashCache,
    pub sync_lock: tokio::sync::Mutex<()>,
    #[cfg(test)]
    test_root: Mutex<Option<PathBuf>>,
}

#[derive(Default)]
pub struct PeerState(pub Arc<Inner>);

pub fn pair_secret(key: &[u8], joiner: &str, host: &str) -> Vec<u8> {
    mac(
        key,
        &[b"onetype-pair-secret", joiner.as_bytes(), host.as_bytes()],
    )
}

pub fn init(app: &AppHandle) {
    let state = app.state::<PeerState>();
    let inner = state.0.clone();
    let _ = inner.app.set(app.clone());
    if let Ok(dir) = app.path().app_data_dir() {
        let path = store_path(dir);
        let store = PeerStore::load(&path);
        let _ = store.save(&path);
        *lock(&inner.store) = store;
        *lock(&inner.path) = Some(path);
    }
    *lock(&inner.name) = sanitize_device_name(&default_device_name());
}

impl Inner {
    pub fn app(&self) -> Option<&AppHandle> {
        self.app.get()
    }

    pub fn root(&self) -> Option<PathBuf> {
        #[cfg(test)]
        if let Some(root) = lock(&self.test_root).clone() {
            return Some(root);
        }
        self.app()?.try_state::<StorageState>()?.current()
    }

    pub fn self_id(&self) -> String {
        lock(&self.store).id.clone()
    }

    pub fn name(&self) -> String {
        lock(&self.name).clone()
    }

    fn pairing_active(&self) -> bool {
        lock(&self.pairing)
            .as_ref()
            .is_some_and(|pairing| pairing.expires > now_ms() && pairing.attempts > 0)
    }

    pub fn hello(&self) -> Hello {
        Hello {
            v: PROTOCOL,
            id: self.self_id(),
            name: self.name(),
            pairing: self.pairing_active(),
        }
    }

    fn has_devices(&self) -> bool {
        !lock(&self.store).devices.is_empty()
    }

    fn save(&self) {
        let path = lock(&self.path).clone();
        if let Some(path) = path {
            let store = lock(&self.store).clone();
            let _ = store.save(&path);
        }
    }

    pub fn device(&self, id: &str) -> Option<TrustedDevice> {
        lock(&self.store).device(id).cloned()
    }

    pub fn remember_nonce(&self, id: &str, nonce: &str) -> bool {
        let now = now_ms();
        let mut nonces = lock(&self.nonces);
        nonces.retain(|_, time| now.saturating_sub(*time) < NONCE_TTL_MS);
        nonces.insert(format!("{id}:{nonce}"), now).is_none()
    }

    pub fn seen(&self, id: &str, peer: &SocketAddr) {
        let mut changed = false;
        {
            let mut store = lock(&self.store);
            if let Some(device) = store.device_mut(id) {
                device.last_seen = now_ms();
                let port = device
                    .addr
                    .as_deref()
                    .and_then(|addr| addr.parse::<SocketAddr>().ok())
                    .map(|addr| addr.port())
                    .unwrap_or(PEER_PORT);
                let addr = SocketAddr::new(peer.ip(), port).to_string();
                if device.addr.as_deref() != Some(addr.as_str()) {
                    device.addr = Some(addr);
                    changed = true;
                }
            }
        }
        if changed {
            self.save();
        }
    }

    fn set_addr(&self, id: &str, addr: &str) {
        let changed = {
            let mut store = lock(&self.store);
            match store.device_mut(id) {
                Some(device) if device.addr.as_deref() != Some(addr) => {
                    device.addr = Some(addr.to_string());
                    device.last_seen = now_ms();
                    true
                }
                Some(device) => {
                    device.last_seen = now_ms();
                    false
                }
                None => false,
            }
        };
        if changed {
            self.save();
        }
    }

    pub fn take_pair_attempt(&self) -> Option<String> {
        let mut pairing = lock(&self.pairing);
        let active = pairing.as_mut()?;
        if active.expires <= now_ms() || active.attempts == 0 {
            return None;
        }
        active.attempts -= 1;
        Some(active.code.clone())
    }

    pub fn stage_pairing(&self, id: &str, name: &str, key: Vec<u8>, addr: SocketAddr) {
        if let Some(pairing) = lock(&self.pairing).as_mut() {
            pairing.staged = Some((id.to_string(), sanitize_device_name(name), key, addr));
        }
    }

    pub fn staged_pairing(&self, id: &str) -> Option<(String, Vec<u8>, SocketAddr)> {
        let pairing = lock(&self.pairing);
        let active = pairing.as_ref()?;
        if active.expires <= now_ms() {
            return None;
        }
        let (staged_id, name, key, addr) = active.staged.as_ref()?;
        (staged_id == id).then(|| (name.clone(), key.clone(), *addr))
    }

    pub fn end_pairing(&self) {
        *lock(&self.pairing) = None;
    }

    pub fn trust(
        &self,
        id: &str,
        name: &str,
        secret: &[u8],
        addr: Option<String>,
    ) -> TrustedDevice {
        let now = now_ms();
        let device = TrustedDevice {
            id: id.to_string(),
            name: sanitize_device_name(name),
            secret: hex(secret),
            sync: true,
            added: now,
            last_seen: now,
            last_sync: 0,
            addr,
        };
        lock(&self.store).upsert(device.clone());
        self.save();
        device
    }

    pub fn forget(&self, id: &str) {
        let removed = lock(&self.store).remove(id);
        if removed {
            self.save();
        }
        lock(&self.plans).retain(|_, plan| plan.peer != id);
        if let Some(root) = self.root() {
            sync::forget_base(&root, id);
        }
    }

    pub fn synced(&self, id: &str) {
        if let Some(device) = lock(&self.store).device_mut(id) {
            device.last_sync = now_ms();
        }
        self.save();
    }

    pub fn changed(&self) {
        if let Some(app) = self.app() {
            let _ = app.emit(CHANGED_EVENT, ());
        }
    }

    fn views(&self, online: &HashMap<String, bool>) -> Vec<DeviceView> {
        let mut list: Vec<DeviceView> = lock(&self.store)
            .devices
            .iter()
            .map(|device| DeviceView {
                id: device.id.clone(),
                name: device.name.clone(),
                sync: device.sync,
                added: device.added,
                last_seen: device.last_seen,
                last_sync: device.last_sync,
                online: online.get(&device.id).copied().unwrap_or(false),
            })
            .collect();
        list.sort_by_key(|view| view.name.to_lowercase());
        list
    }

    fn port(&self) -> Option<u16> {
        lock(&self.service).as_ref().map(|service| service.port)
    }
}

async fn ensure_service(inner: &Arc<Inner>) -> AppResult<u16> {
    if let Some(port) = inner.port() {
        return Ok(port);
    }
    let listener = match TcpListener::bind((Ipv4Addr::UNSPECIFIED, PEER_PORT)).await {
        Ok(listener) => listener,
        Err(_) => TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).await?,
    };
    let port = listener.local_addr()?.port();
    let (stop, mut stop_rx) = watch::channel(false);
    let router = server::router(inner.clone());
    let mut tasks = vec![tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            let _ = stop_rx.wait_for(|stopped| *stopped).await;
        })
        .await;
    })];
    if let Some(task) = discovery::spawn_responder(inner.clone(), port).await {
        tasks.push(task);
    }
    let mdns = discovery::register(&inner.self_id(), &inner.name(), port);
    let mut slot = lock(&inner.service);
    if let Some(existing) = slot.as_ref() {
        let _ = stop.send(true);
        for task in tasks {
            task.abort();
        }
        return Ok(existing.port);
    }
    *slot = Some(Service {
        port,
        stop,
        tasks,
        mdns,
    });
    Ok(port)
}

fn stop_service(inner: &Inner) {
    if let Some(service) = lock(&inner.service).take() {
        let _ = service.stop.send(true);
        for task in service.tasks.into_iter().skip(1) {
            task.abort();
        }
        if let Some(registration) = service.mdns {
            registration.stop();
        }
    }
}

fn stop_if_idle(inner: &Inner) {
    if !inner.has_devices() && !inner.pairing_active() {
        stop_service(inner);
    }
}

fn not_found() -> AppError {
    AppError::invalid(pick(
        "Perangkat tidak ditemukan.",
        "The device was not found.",
    ))
}

fn active_root(inner: &Inner) -> AppResult<PathBuf> {
    inner.root().ok_or_else(|| {
        AppError::invalid(pick(
            "Folder penyimpanan belum dipilih.",
            "No storage folder has been chosen yet.",
        ))
    })
}

async fn reach(inner: &Arc<Inner>, id: &str) -> AppResult<Peer> {
    let device = inner.device(id).ok_or_else(not_found)?;
    let secret = unhex(&device.secret).ok_or_else(not_found)?;
    let mut addr = None;
    if let Some(known) = device.addr.as_deref() {
        if let Some(hello) = client::get_json::<Hello>(known, "/v2/hello").await {
            if hello.id == id {
                addr = Some(known.to_string());
            }
        }
    }
    if addr.is_none() {
        let found = discovery::discover(Duration::from_millis(1800), Some(id)).await;
        addr = found
            .into_iter()
            .find(|offer| offer.id == id)
            .map(|offer| offer.addr);
    }
    let addr = addr.ok_or_else(client::unreachable)?;
    inner.set_addr(id, &addr);
    Ok(Peer {
        addr,
        self_id: inner.self_id(),
        secret,
    })
}

pub fn save_inbox(root: &Path, raw_name: &str, data: &[u8]) -> AppResult<(String, &'static str)> {
    if data.len() > MAX_INBOX_FILE {
        return Err(AppError::invalid(pick(
            "File melebihi batas 10 MB.",
            "The file exceeds the 10 MB limit.",
        )));
    }
    let name = sanitize_file_name(raw_name);
    if note_extension(&name).is_none() {
        return Err(AppError::invalid(pick(
            "Hanya file .md dan .txt yang bisa diterima.",
            "Only .md and .txt files can be received.",
        )));
    }
    let wanted = root.join(&name);
    if wanted.is_file() {
        if let Ok(existing) = std::fs::read(&wanted) {
            if conflict::same_content(&existing, data) {
                return Ok((name, "same"));
            }
        }
    }
    let target = library::unique_path(&wanted)?;
    library::write_atomic(&target, data)?;
    let saved = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or(name);
    Ok((saved, "saved"))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeersInfo {
    pub id: String,
    pub name: String,
    pub running: bool,
    pub devices: Vec<DeviceView>,
}

fn info(inner: &Inner, online: &HashMap<String, bool>) -> PeersInfo {
    PeersInfo {
        id: inner.self_id(),
        name: inner.name(),
        running: inner.port().is_some(),
        devices: inner.views(online),
    }
}

#[tauri::command]
pub async fn peers_start(
    state: State<'_, PeerState>,
    name: Option<String>,
) -> AppResult<PeersInfo> {
    let inner = state.0.clone();
    if let Some(name) = name.filter(|name| !name.trim().is_empty()) {
        *lock(&inner.name) = sanitize_device_name(&name);
    }
    if inner.has_devices() {
        let _ = ensure_service(&inner).await;
    }
    Ok(info(&inner, &HashMap::new()))
}

#[tauri::command]
pub async fn peers_list(state: State<'_, PeerState>, probe: Option<bool>) -> AppResult<PeersInfo> {
    let inner = state.0.clone();
    let mut online = HashMap::new();
    if probe.unwrap_or(false) && inner.has_devices() {
        let devices = lock(&inner.store).devices.clone();
        let mut checks = Vec::new();
        for device in devices {
            checks.push(tokio::spawn(async move {
                let addr = device.addr.clone()?;
                let hello = client::get_json::<Hello>(&addr, "/v2/hello").await?;
                (hello.id == device.id).then_some((device.id, addr))
            }));
        }
        let found = discovery::discover(Duration::from_millis(1500), None).await;
        for check in checks {
            if let Ok(Some((id, addr))) = check.await {
                inner.set_addr(&id, &addr);
                online.insert(id, true);
            }
        }
        for offer in found {
            if inner.device(&offer.id).is_some() {
                inner.set_addr(&offer.id, &offer.addr);
                online.insert(offer.id, true);
            }
        }
    }
    Ok(info(&inner, &online))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairCode {
    pub code: String,
    pub expires_at: u64,
    pub name: String,
}

#[tauri::command]
pub async fn peers_pair_host(state: State<'_, PeerState>) -> AppResult<PairCode> {
    let inner = state.0.clone();
    let code = crate::transfer::protocol::generate_code();
    let expires = now_ms() + PAIR_TTL_MS;
    *lock(&inner.pairing) = Some(Pairing {
        code: code.clone(),
        expires,
        attempts: PAIR_ATTEMPTS,
        staged: None,
    });
    ensure_service(&inner).await?;
    Ok(PairCode {
        code,
        expires_at: expires,
        name: inner.name(),
    })
}

#[tauri::command]
pub fn peers_pair_cancel(state: State<'_, PeerState>) {
    state.0.end_pairing();
    stop_if_idle(&state.0);
}

fn wrong_code() -> AppError {
    AppError::transfer(pick(
        "Kode tidak cocok atau sudah kedaluwarsa.",
        "The code does not match or has expired.",
    ))
}

async fn join(
    inner: &Arc<Inner>,
    offer: &discovery::Offer,
    code: &str,
    port: u16,
) -> AppResult<TrustedDevice> {
    let self_id = inner.self_id();
    let (spake, outbound) = Spake2::<Ed25519Group>::start_a(
        &Password::new(code.as_bytes()),
        &Identity::new(self_id.as_bytes()),
        &Identity::new(offer.id.as_bytes()),
    );
    let start = PairStart {
        id: self_id.clone(),
        name: inner.name(),
        msg: hex(&outbound),
        port,
    };
    let (status, reply) =
        client::post_json::<_, PairReply>(&offer.addr, "/v2/pair/start", &start).await?;
    let reply = match reply {
        Some(reply) if reply.id == offer.id => reply,
        _ if status == StatusCode::GONE => return Err(wrong_code()),
        _ => return Err(client::rejected(status)),
    };
    let incoming = unhex(&reply.msg).ok_or_else(wrong_code)?;
    let key = spake.finish(&incoming).map_err(|_| wrong_code())?;
    if !mac_matches(
        &key,
        &[b"confirm-b", self_id.as_bytes(), offer.id.as_bytes()],
        &reply.confirm,
    ) {
        return Err(wrong_code());
    }
    let finish = PairFinish {
        id: self_id.clone(),
        confirm: hex(&mac(
            &key,
            &[b"confirm-a", self_id.as_bytes(), offer.id.as_bytes()],
        )),
    };
    let (status, _) =
        client::post_json::<_, serde_json::Value>(&offer.addr, "/v2/pair/finish", &finish).await?;
    if !status.is_success() {
        return Err(wrong_code());
    }
    let secret = pair_secret(&key, &self_id, &offer.id);
    Ok(inner.trust(&offer.id, &reply.name, &secret, Some(offer.addr.clone())))
}

#[tauri::command]
pub async fn peers_pair_join(state: State<'_, PeerState>, code: String) -> AppResult<DeviceView> {
    let inner = state.0.clone();
    let code = crate::transfer::protocol::normalize_code(&code).ok_or_else(wrong_code)?;
    let port = ensure_service(&inner).await?;
    let hosts: Vec<discovery::Offer> = discovery::discover(Duration::from_millis(2000), None)
        .await
        .into_iter()
        .filter(|offer| offer.pairing && offer.id != inner.self_id())
        .collect();
    if hosts.is_empty() {
        stop_if_idle(&inner);
        return Err(AppError::transfer(pick(
            "Tidak ada perangkat yang sedang menampilkan kode. Pastikan keduanya di jaringan yang sama.",
            "No device is showing a code. Make sure both are on the same network.",
        )));
    }
    let mut last = wrong_code();
    for offer in hosts {
        match join(&inner, &offer, &code, port).await {
            Ok(device) => {
                let mut online = HashMap::new();
                online.insert(device.id.clone(), true);
                if let Some(app) = inner.app() {
                    let _ = app.emit(PAIR_EVENT, device.name.clone());
                }
                return inner
                    .views(&online)
                    .into_iter()
                    .find(|view| view.id == device.id)
                    .ok_or_else(not_found);
            }
            Err(error) => last = error,
        }
    }
    stop_if_idle(&inner);
    Err(last)
}

#[tauri::command]
pub async fn peers_remove(state: State<'_, PeerState>, id: String) -> AppResult<()> {
    let inner = state.0.clone();
    if inner.device(&id).is_none() {
        return Err(not_found());
    }
    if let Some(device) = inner.device(&id) {
        if let (Some(addr), Some(secret)) = (device.addr.clone(), unhex(&device.secret)) {
            let peer = Peer {
                addr,
                self_id: inner.self_id(),
                secret,
            };
            let _ = tokio::time::timeout(
                Duration::from_secs(3),
                peer.call(Method::POST, "/v2/unpair", Vec::new()),
            )
            .await;
        }
    }
    inner.forget(&id);
    stop_if_idle(&inner);
    Ok(())
}

#[tauri::command]
pub fn peers_set_sync(state: State<'_, PeerState>, id: String, on: bool) -> AppResult<()> {
    let inner = &state.0;
    {
        let mut store = lock(&inner.store);
        let device = store.device_mut(&id).ok_or_else(not_found)?;
        device.sync = on;
    }
    inner.save();
    if !on {
        lock(&inner.plans).retain(|_, plan| plan.peer != id);
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendSummary {
    pub saved: usize,
    pub same: usize,
}

#[tauri::command]
pub async fn peers_send(
    state: State<'_, PeerState>,
    storage: State<'_, StorageState>,
    id: String,
    paths: Vec<String>,
) -> AppResult<SendSummary> {
    let inner = state.0.clone();
    let dir = storage.current().ok_or_else(|| {
        AppError::invalid(pick(
            "Folder penyimpanan belum dipilih.",
            "No storage folder has been chosen yet.",
        ))
    })?;
    let files = library::blocking(move || load_outgoing(&dir, &paths)).await?;
    let peer = reach(&inner, &id).await?;
    let mut summary = SendSummary { saved: 0, same: 0 };
    for file in files {
        let path = format!("/v2/inbox?name={}", encode(&file.name));
        let reply: serde_json::Value = peer.json(Method::POST, &path, file.data.to_vec()).await?;
        if reply.get("status").and_then(|value| value.as_str()) == Some("same") {
            summary.same += 1;
        } else {
            summary.saved += 1;
        }
    }
    Ok(summary)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPreview {
    pub plan_id: String,
    pub device: String,
    pub pull: usize,
    pub push: usize,
    pub delete_local: usize,
    pub delete_remote: usize,
    pub same: usize,
    pub conflicts: Vec<Conflict>,
}

fn sync_off() -> AppError {
    AppError::invalid(pick(
        "Sinkronisasi dimatikan untuk perangkat ini.",
        "Sync is turned off for this device.",
    ))
}

fn hashes(list: &[Entry]) -> HashMap<String, String> {
    list.iter()
        .map(|entry| (entry.rel.clone(), entry.hash.clone()))
        .collect()
}

fn split_rel(rel: &str) -> (String, String) {
    match rel.rsplit_once('/') {
        Some((folder, name)) => (folder.to_string(), name.to_string()),
        None => (String::new(), rel.to_string()),
    }
}

#[tauri::command]
pub async fn peers_sync_plan(state: State<'_, PeerState>, id: String) -> AppResult<SyncPreview> {
    plan_sync(&state.0, id).await
}

async fn plan_sync(inner: &Arc<Inner>, id: String) -> AppResult<SyncPreview> {
    let inner = inner.clone();
    let device = inner.device(&id).ok_or_else(not_found)?;
    if !device.sync {
        return Err(sync_off());
    }
    let root = active_root(&inner)?;
    let peer = reach(&inner, &id).await?;
    let remote: Vec<Entry> = peer
        .json(Method::GET, "/v2/sync/manifest", Vec::new())
        .await?;
    let shared = inner.clone();
    let scan_root = root.clone();
    let local = library::blocking(move || Ok(sync::manifest(&scan_root, &shared.cache))).await?;
    let base = sync::load_base(&root, &id);
    let mut plan = sync::plan(&local, &remote, &base);
    let local_map = hashes(&local);
    let remote_map = hashes(&remote);
    let mut conflicts = Vec::new();
    let mut views = Vec::new();
    let mut resolved = Vec::new();
    for rel in std::mem::take(&mut plan.conflicts) {
        let path = format!("/v2/sync/file?rel={}", encode(&rel));
        let theirs = peer.ok(Method::GET, &path, Vec::new()).await?;
        let local_path = sync::target(&root, &rel)?;
        let mine = std::fs::read(&local_path).unwrap_or_default();
        if conflict::same_content(&mine, &theirs) {
            resolved.push(rel);
            continue;
        }
        let meta = std::fs::metadata(&local_path).ok();
        let (folder, name) = split_rel(&rel);
        let changes = if note_extension(&name).is_some() {
            conflict::compare(&conflict::normalize(&mine), &conflict::normalize(&theirs))
        } else {
            conflict::unavailable()
        };
        views.push(Conflict {
            id: conflicts.len(),
            name,
            folder,
            path: local_path.to_string_lossy().into_owned(),
            original: rel.clone(),
            existing_size: meta.as_ref().map(|meta| meta.len()).unwrap_or_default(),
            existing_modified: meta.as_ref().map(library::modified_ms).unwrap_or_default(),
            incoming_size: theirs.len() as u64,
            changes,
        });
        conflicts.push((rel, theirs));
    }
    plan.push.extend(resolved);
    let plan_id = random_hex(8);
    let preview = SyncPreview {
        plan_id: plan_id.clone(),
        device: device.name.clone(),
        pull: plan.pull.len(),
        push: plan.push.len(),
        delete_local: plan.delete_local.len(),
        delete_remote: plan.delete_remote.len(),
        same: plan.same.len(),
        conflicts: views,
    };
    let mut plans = lock(&inner.plans);
    plans.retain(|_, pending| pending.peer != id);
    plans.insert(
        plan_id,
        PendingPlan {
            peer: id,
            plan,
            local: local_map,
            remote: remote_map,
            conflicts,
        },
    );
    Ok(preview)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncChoice {
    pub id: usize,
    pub action: Resolution,
}

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncSummary {
    pub pulled: usize,
    pub pushed: usize,
    pub deleted: usize,
    pub copies: usize,
    pub failed: usize,
}

struct Applier<'a> {
    root: &'a Path,
    peer: &'a Peer,
    local: &'a HashMap<String, String>,
    remote: &'a HashMap<String, String>,
}

impl Applier<'_> {
    fn expect_local(&self, rel: &str) -> String {
        self.local
            .get(rel)
            .cloned()
            .unwrap_or_else(|| "none".to_string())
    }

    fn expect_remote(&self, rel: &str) -> String {
        self.remote
            .get(rel)
            .cloned()
            .unwrap_or_else(|| "none".to_string())
    }

    fn write_local(&self, rel: &str, expect: &str, data: &[u8]) -> AppResult<()> {
        if sync::put_checked(self.root, rel, expect, data)? {
            Ok(())
        } else {
            Err(client::rejected(StatusCode::CONFLICT))
        }
    }

    async fn upload(&self, rel: &str, expect: &str, data: Vec<u8>) -> AppResult<()> {
        let path = format!(
            "/v2/sync/file?rel={}&expect={}",
            encode(rel),
            encode(expect)
        );
        self.peer.ok(Method::PUT, &path, data).await.map(|_| ())
    }

    async fn pull(&self, rel: &str) -> AppResult<String> {
        let path = format!("/v2/sync/file?rel={}", encode(rel));
        let data = self.peer.ok(Method::GET, &path, Vec::new()).await?;
        let hash = sha256_hex(&data);
        if Some(&hash) != self.remote.get(rel) {
            return Err(client::rejected(StatusCode::CONFLICT));
        }
        self.write_local(rel, &self.expect_local(rel), &data)?;
        Ok(hash)
    }

    async fn push(&self, rel: &str) -> AppResult<String> {
        let data = std::fs::read(sync::target(self.root, rel)?)?;
        let hash = sha256_hex(&data);
        if Some(&hash) != self.local.get(rel) {
            return Err(client::rejected(StatusCode::CONFLICT));
        }
        self.upload(rel, &self.expect_remote(rel), data).await?;
        Ok(hash)
    }

    async fn delete_remote(&self, rel: &str) -> AppResult<()> {
        let path = format!(
            "/v2/sync/delete?rel={}&expect={}",
            encode(rel),
            encode(&self.expect_remote(rel))
        );
        self.peer
            .ok(Method::POST, &path, Vec::new())
            .await
            .map(|_| ())
    }
}

#[tauri::command]
pub async fn peers_sync_apply(
    state: State<'_, PeerState>,
    plan_id: String,
    choices: Vec<SyncChoice>,
) -> AppResult<SyncSummary> {
    apply_sync(&state.0, plan_id, choices).await
}

async fn apply_sync(
    inner: &Arc<Inner>,
    plan_id: String,
    choices: Vec<SyncChoice>,
) -> AppResult<SyncSummary> {
    let inner = inner.clone();
    let pending = lock(&inner.plans).remove(&plan_id).ok_or_else(|| {
        AppError::invalid(pick(
            "Rencana sinkronisasi sudah tidak berlaku. Coba lagi.",
            "The sync plan is no longer valid. Try again.",
        ))
    })?;
    let device = inner.device(&pending.peer).ok_or_else(not_found)?;
    if !device.sync {
        return Err(sync_off());
    }
    let root = active_root(&inner)?;
    let peer = reach(&inner, &pending.peer).await?;
    let _guard = inner.sync_lock.lock().await;
    let old_base = sync::load_base(&root, &pending.peer);
    let mut base: HashMap<String, String> = HashMap::new();
    let mut summary = SyncSummary::default();
    let applier = Applier {
        root: &root,
        peer: &peer,
        local: &pending.local,
        remote: &pending.remote,
    };
    let keep_old = |base: &mut HashMap<String, String>, rel: &str| {
        if let Some(hash) = old_base.get(rel) {
            base.insert(rel.to_string(), hash.clone());
        }
    };
    for rel in &pending.plan.same {
        if let Some(hash) = pending.local.get(rel) {
            base.insert(rel.clone(), hash.clone());
        }
    }
    for rel in &pending.plan.pull {
        match applier.pull(rel).await {
            Ok(hash) => {
                base.insert(rel.clone(), hash);
                summary.pulled += 1;
            }
            Err(_) => {
                keep_old(&mut base, rel);
                summary.failed += 1;
            }
        }
    }
    for rel in &pending.plan.push {
        match applier.push(rel).await {
            Ok(hash) => {
                base.insert(rel.clone(), hash);
                summary.pushed += 1;
            }
            Err(_) => {
                keep_old(&mut base, rel);
                summary.failed += 1;
            }
        }
    }
    for rel in &pending.plan.delete_local {
        match sync::delete_checked(&root, rel, &applier.expect_local(rel)) {
            Ok(true) => summary.deleted += 1,
            _ => {
                keep_old(&mut base, rel);
                summary.failed += 1;
            }
        }
    }
    for rel in &pending.plan.delete_remote {
        match applier.delete_remote(rel).await {
            Ok(()) => summary.deleted += 1,
            Err(_) => {
                keep_old(&mut base, rel);
                summary.failed += 1;
            }
        }
    }
    let actions: HashMap<usize, Resolution> = choices
        .into_iter()
        .map(|choice| (choice.id, choice.action))
        .collect();
    for (index, (rel, theirs)) in pending.conflicts.iter().enumerate() {
        let action = actions.get(&index).copied().unwrap_or(Resolution::Skip);
        let result: AppResult<()> = async {
            match action {
                Resolution::Skip => {
                    let hash = applier.push(rel).await?;
                    base.insert(rel.clone(), hash);
                    summary.pushed += 1;
                }
                Resolution::Replace => {
                    let hash = sha256_hex(theirs);
                    applier.write_local(rel, &applier.expect_local(rel), theirs)?;
                    base.insert(rel.clone(), hash);
                    summary.pulled += 1;
                }
                Resolution::KeepBoth => {
                    let copy = sync::conflict_copy_rel(&root, rel, &device.name);
                    applier.write_local(&copy, "none", theirs)?;
                    applier.upload(&copy, "none", theirs.clone()).await?;
                    base.insert(copy, sha256_hex(theirs));
                    let hash = applier.push(rel).await?;
                    base.insert(rel.clone(), hash);
                    summary.copies += 1;
                }
            }
            Ok(())
        }
        .await;
        if result.is_err() {
            keep_old(&mut base, rel);
            summary.failed += 1;
        }
    }
    sync::save_base(&root, &pending.peer, &base)?;
    let body = serde_json::to_vec(&base).unwrap_or_default();
    peer.ok(Method::POST, "/v2/sync/commit", body).await?;
    inner.synced(&pending.peer);
    Ok(summary)
}

#[tauri::command]
pub fn peers_sync_discard(state: State<'_, PeerState>, plan_id: String) {
    lock(&state.0.plans).remove(&plan_id);
}

#[cfg(test)]
mod tests;
