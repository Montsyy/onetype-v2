use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Query, State};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use tauri::Emitter;

use super::auth::{
    hex, mac, mac_matches, request_parts, response_parts, sha256_hex, unhex, DEVICE_HEADER,
    MAX_SKEW_MS, NONCE_HEADER, SIG_HEADER, TIME_HEADER,
};
use super::store::TrustedDevice;
use super::sync::{self, MAX_SYNC_FILE};
use super::{
    pair_secret, InboxEvent, Inner, CHANGED_EVENT, INBOX_EVENT, PAIR_EVENT, PROTOCOL, UNPAIR_EVENT,
};
use crate::library::now_ms;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub v: u32,
    pub id: String,
    pub name: String,
    pub pairing: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairStart {
    pub id: String,
    pub name: String,
    pub msg: String,
    #[serde(default)]
    pub port: u16,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairReply {
    pub id: String,
    pub name: String,
    pub msg: String,
    pub confirm: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairFinish {
    pub id: String,
    pub confirm: String,
}

type Shared = Arc<Inner>;

struct Authed {
    device: TrustedDevice,
    nonce: String,
}

fn signed(secret: &[u8], nonce: &str, status: StatusCode, body: Vec<u8>, json: bool) -> Response {
    let signature = hex(&mac(
        secret,
        &response_parts(nonce, status.as_str(), &sha256_hex(&body)),
    ));
    let mut response = (status, body).into_response();
    let headers = response.headers_mut();
    if let Ok(value) = signature.parse() {
        headers.insert(SIG_HEADER, value);
    }
    if json {
        if let Ok(value) = "application/json".parse() {
            headers.insert(axum::http::header::CONTENT_TYPE, value);
        }
    }
    response
}

fn reply(auth: &Authed, status: StatusCode, body: Vec<u8>) -> Response {
    let secret = unhex(&auth.device.secret).unwrap_or_default();
    signed(&secret, &auth.nonce, status, body, false)
}

fn reply_json<T: Serialize>(auth: &Authed, value: &T) -> Response {
    let secret = unhex(&auth.device.secret).unwrap_or_default();
    signed(
        &secret,
        &auth.nonce,
        StatusCode::OK,
        serde_json::to_vec(value).unwrap_or_default(),
        true,
    )
}

fn header<'a>(headers: &'a HeaderMap, key: &str) -> &'a str {
    headers
        .get(key)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
}

fn authorize(
    inner: &Inner,
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    body: &[u8],
    peer: SocketAddr,
) -> Result<Authed, StatusCode> {
    let id = header(headers, DEVICE_HEADER);
    let time = header(headers, TIME_HEADER);
    let nonce = header(headers, NONCE_HEADER);
    let signature = header(headers, SIG_HEADER);
    let device = inner.device(id).ok_or(StatusCode::UNAUTHORIZED)?;
    let sent: u64 = time.parse().map_err(|_| StatusCode::UNAUTHORIZED)?;
    if now_ms().abs_diff(sent) > MAX_SKEW_MS || nonce.len() < 16 || nonce.len() > 64 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let secret = unhex(&device.secret).ok_or(StatusCode::UNAUTHORIZED)?;
    let path = uri
        .path_and_query()
        .map(|value| value.as_str())
        .unwrap_or("/");
    let body_hash = sha256_hex(body);
    let parts = request_parts(method.as_str(), path, time, nonce, &body_hash);
    if !mac_matches(&secret, &parts, signature) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if !inner.remember_nonce(id, nonce) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    inner.seen(id, &peer);
    Ok(Authed {
        device,
        nonce: nonce.to_string(),
    })
}

macro_rules! authed {
    ($inner:expr, $method:expr, $uri:expr, $headers:expr, $body:expr, $peer:expr) => {
        match authorize(&$inner, &$method, &$uri, &$headers, &$body, $peer) {
            Ok(auth) => auth,
            Err(status) => return status.into_response(),
        }
    };
}

async fn hello(State(inner): State<Shared>) -> Json<Hello> {
    let mut hello = inner.hello();
    hello.v = PROTOCOL;
    Json(hello)
}

async fn pair_start(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(body): Json<PairStart>,
) -> Response {
    if body.id.len() != 32 || !body.id.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Some(code) = inner.take_pair_attempt() else {
        return StatusCode::GONE.into_response();
    };
    let Some(incoming) = unhex(&body.msg) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let self_id = inner.self_id();
    let (state, outbound) = Spake2::<Ed25519Group>::start_b(
        &Password::new(code.as_bytes()),
        &Identity::new(body.id.as_bytes()),
        &Identity::new(self_id.as_bytes()),
    );
    let Ok(key) = state.finish(&incoming) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let confirm = hex(&mac(
        &key,
        &[b"confirm-b", body.id.as_bytes(), self_id.as_bytes()],
    ));
    inner.stage_pairing(
        &body.id,
        &body.name,
        key,
        SocketAddr::new(peer.ip(), body.port),
    );
    Json(PairReply {
        id: self_id,
        name: inner.name(),
        msg: hex(&outbound),
        confirm,
    })
    .into_response()
}

async fn pair_finish(State(inner): State<Shared>, Json(body): Json<PairFinish>) -> Response {
    let self_id = inner.self_id();
    let Some((name, key, addr)) = inner.staged_pairing(&body.id) else {
        return StatusCode::GONE.into_response();
    };
    if !mac_matches(
        &key,
        &[b"confirm-a", body.id.as_bytes(), self_id.as_bytes()],
        &body.confirm,
    ) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let secret = pair_secret(&key, &body.id, &self_id);
    let device = inner.trust(&body.id, &name, &secret, Some(addr.to_string()));
    if let Some(app) = inner.app() {
        let _ = app.emit(PAIR_EVENT, device.name);
    }
    inner.end_pairing();
    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn unpair(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = authed!(inner, method, uri, headers, body, peer);
    let response = reply(&auth, StatusCode::OK, Vec::new());
    inner.forget(&auth.device.id);
    if let Some(app) = inner.app() {
        let _ = app.emit(UNPAIR_EVENT, auth.device.name.clone());
    }
    response
}

async fn inbox(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Query(query): Query<HashMap<String, String>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = authed!(inner, method, uri, headers, body, peer);
    let Some(root) = inner.root() else {
        return reply(&auth, StatusCode::PRECONDITION_FAILED, Vec::new());
    };
    let name = query.get("name").cloned().unwrap_or_default();
    let result =
        tauri::async_runtime::spawn_blocking(move || super::save_inbox(&root, &name, &body)).await;
    match result {
        Ok(Ok((saved, status))) => {
            if let Some(app) = inner.app() {
                let _ = app.emit(
                    INBOX_EVENT,
                    InboxEvent {
                        from: auth.device.name.clone(),
                        name: saved.clone(),
                        status: status.to_string(),
                    },
                );
            }
            reply_json(
                &auth,
                &serde_json::json!({ "saved": saved, "status": status }),
            )
        }
        _ => reply(&auth, StatusCode::BAD_REQUEST, Vec::new()),
    }
}

fn sync_guard(inner: &Inner, auth: &Authed) -> Option<Response> {
    if !inner
        .device(&auth.device.id)
        .is_some_and(|device| device.sync)
    {
        return Some(reply(auth, StatusCode::FORBIDDEN, Vec::new()));
    }
    if inner.root().is_none() {
        return Some(reply(auth, StatusCode::PRECONDITION_FAILED, Vec::new()));
    }
    None
}

async fn manifest(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = authed!(inner, method, uri, headers, body, peer);
    if let Some(response) = sync_guard(&inner, &auth) {
        return response;
    }
    let root = inner.root().unwrap_or_default();
    let shared = inner.clone();
    let list =
        tauri::async_runtime::spawn_blocking(move || sync::manifest(&root, &shared.cache)).await;
    match list {
        Ok(list) => reply_json(&auth, &list),
        Err(_) => reply(&auth, StatusCode::INTERNAL_SERVER_ERROR, Vec::new()),
    }
}

async fn read_file(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Query(query): Query<HashMap<String, String>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = authed!(inner, method, uri, headers, body, peer);
    if let Some(response) = sync_guard(&inner, &auth) {
        return response;
    }
    let root = inner.root().unwrap_or_default();
    let rel = query.get("rel").cloned().unwrap_or_default();
    let data = tauri::async_runtime::spawn_blocking(move || {
        let path = sync::target(&root, &rel).ok()?;
        let meta = std::fs::metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > MAX_SYNC_FILE {
            return None;
        }
        std::fs::read(path).ok()
    })
    .await
    .ok()
    .flatten();
    match data {
        Some(data) => reply(&auth, StatusCode::OK, data),
        None => reply(&auth, StatusCode::NOT_FOUND, Vec::new()),
    }
}

async fn write_file(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Query(query): Query<HashMap<String, String>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = authed!(inner, method, uri, headers, body, peer);
    if let Some(response) = sync_guard(&inner, &auth) {
        return response;
    }
    if body.len() as u64 > MAX_SYNC_FILE {
        return reply(&auth, StatusCode::PAYLOAD_TOO_LARGE, Vec::new());
    }
    let root = inner.root().unwrap_or_default();
    let rel = query.get("rel").cloned().unwrap_or_default();
    let expect = query
        .get("expect")
        .cloned()
        .unwrap_or_else(|| "none".to_string());
    let _guard = inner.sync_lock.lock().await;
    let result = tauri::async_runtime::spawn_blocking(move || {
        sync::put_checked(&root, &rel, &expect, &body)
    })
    .await;
    match result {
        Ok(Ok(true)) => {
            inner.changed();
            reply(&auth, StatusCode::OK, Vec::new())
        }
        Ok(Ok(false)) => reply(&auth, StatusCode::CONFLICT, Vec::new()),
        _ => reply(&auth, StatusCode::BAD_REQUEST, Vec::new()),
    }
}

async fn delete_file(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Query(query): Query<HashMap<String, String>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = authed!(inner, method, uri, headers, body, peer);
    if let Some(response) = sync_guard(&inner, &auth) {
        return response;
    }
    let root = inner.root().unwrap_or_default();
    let rel = query.get("rel").cloned().unwrap_or_default();
    let expect = query.get("expect").cloned().unwrap_or_default();
    let _guard = inner.sync_lock.lock().await;
    let result =
        tauri::async_runtime::spawn_blocking(move || sync::delete_checked(&root, &rel, &expect))
            .await;
    match result {
        Ok(Ok(true)) => {
            inner.changed();
            reply(&auth, StatusCode::OK, Vec::new())
        }
        Ok(Ok(false)) => reply(&auth, StatusCode::CONFLICT, Vec::new()),
        _ => reply(&auth, StatusCode::BAD_REQUEST, Vec::new()),
    }
}

async fn commit(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = authed!(inner, method, uri, headers, body, peer);
    if let Some(response) = sync_guard(&inner, &auth) {
        return response;
    }
    let Ok(base) = serde_json::from_slice::<HashMap<String, String>>(&body) else {
        return reply(&auth, StatusCode::BAD_REQUEST, Vec::new());
    };
    let root = inner.root().unwrap_or_default();
    let id = auth.device.id.clone();
    let saved =
        tauri::async_runtime::spawn_blocking(move || sync::save_base(&root, &id, &base)).await;
    inner.synced(&auth.device.id);
    if let Some(app) = inner.app() {
        let _ = app.emit(CHANGED_EVENT, auth.device.name.clone());
    }
    match saved {
        Ok(Ok(())) => reply(&auth, StatusCode::OK, Vec::new()),
        _ => reply(&auth, StatusCode::INTERNAL_SERVER_ERROR, Vec::new()),
    }
}

pub fn router(inner: Shared) -> Router {
    Router::new()
        .route("/v2/hello", get(hello))
        .route("/v2/pair/start", post(pair_start))
        .route("/v2/pair/finish", post(pair_finish))
        .route("/v2/unpair", post(unpair))
        .route("/v2/inbox", post(inbox))
        .route("/v2/sync/manifest", get(manifest))
        .route("/v2/sync/file", get(read_file).put(write_file))
        .route("/v2/sync/delete", post(delete_file))
        .route("/v2/sync/commit", post(commit))
        .layer(DefaultBodyLimit::max(MAX_SYNC_FILE as usize + 1024))
        .with_state(inner)
}
