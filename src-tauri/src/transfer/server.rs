use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::protocol::{
    token_matches, DoneBody, Manifest, ManifestFile, PROTOCOL_VERSION, TOKEN_HEADER,
};

const MAX_FAILURES: u32 = 10;
const SHUTDOWN_GRACE: Duration = Duration::from_secs(3);

pub type Emit<T> = Arc<dyn Fn(T) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct OutgoingFile {
    pub name: String,
    pub folder: String,
    pub data: Bytes,
}

pub struct SendConfig {
    pub session_id: u64,
    pub token: String,
    pub device: String,
    pub files: Vec<OutgoingFile>,
    pub ttl: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Completed(usize),
    Expired,
    Cancelled,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SendState {
    Connected,
    Sending,
    Completed,
    Expired,
    Cancelled,
    Blocked,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendEvent {
    pub session_id: u64,
    pub state: SendState,
    pub peer: Option<String>,
    pub sent: usize,
    pub total: usize,
}

pub struct RunningSend {
    pub port: u16,
    pub stop: watch::Sender<Option<StopReason>>,
    pub done: JoinHandle<StopReason>,
}

#[derive(Default)]
struct Progress {
    peer: Option<IpAddr>,
    failures: u32,
    served: Vec<bool>,
}

struct Shared {
    session_id: u64,
    token: String,
    device: String,
    files: Vec<OutgoingFile>,
    progress: Mutex<Progress>,
    stop: watch::Sender<Option<StopReason>>,
    emit: Emit<SendEvent>,
}

impl Shared {
    fn progress(&self) -> MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn event(&self, state: SendState) -> SendEvent {
        let progress = self.progress();
        SendEvent {
            session_id: self.session_id,
            state,
            peer: progress.peer.map(|ip| ip.to_string()),
            sent: progress.served.iter().filter(|s| **s).count(),
            total: self.files.len(),
        }
    }

    fn authorize(&self, headers: &HeaderMap, peer: IpAddr) -> Result<(), StatusCode> {
        if self.stop.borrow().is_some() {
            return Err(StatusCode::GONE);
        }
        let given = headers
            .get(TOKEN_HEADER)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        let mut progress = self.progress();
        if !token_matches(&self.token, given) {
            progress.failures += 1;
            let blocked = progress.failures >= MAX_FAILURES;
            drop(progress);
            if blocked {
                self.stop.send_replace(Some(StopReason::Blocked));
            }
            return Err(StatusCode::UNAUTHORIZED);
        }
        match progress.peer {
            Some(locked) if locked != peer => Err(StatusCode::CONFLICT),
            Some(_) => Ok(()),
            None => {
                progress.peer = Some(peer);
                drop(progress);
                (self.emit)(self.event(SendState::Connected));
                Ok(())
            }
        }
    }
}

fn peer_ip(addr: SocketAddr) -> IpAddr {
    match addr.ip() {
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .map(IpAddr::V4)
            .unwrap_or(IpAddr::V6(v6)),
        ip => ip,
    }
}

async fn manifest(
    State(shared): State<Arc<Shared>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(status) = shared.authorize(&headers, peer_ip(addr)) {
        return status.into_response();
    }
    let files = shared
        .files
        .iter()
        .enumerate()
        .map(|(id, file)| ManifestFile {
            id,
            name: file.name.clone(),
            folder: file.folder.clone(),
            size: file.data.len() as u64,
        })
        .collect();
    Json(Manifest {
        v: PROTOCOL_VERSION,
        sender: shared.device.clone(),
        files,
    })
    .into_response()
}

async fn file(
    State(shared): State<Arc<Shared>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Path(id): Path<usize>,
    headers: HeaderMap,
) -> Response {
    if let Err(status) = shared.authorize(&headers, peer_ip(addr)) {
        return status.into_response();
    }
    let Some(entry) = shared.files.get(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let newly_served = !std::mem::replace(&mut shared.progress().served[id], true);
    if newly_served {
        (shared.emit)(shared.event(SendState::Sending));
    }
    (
        [(header::CONTENT_TYPE, "application/octet-stream")],
        entry.data.clone(),
    )
        .into_response()
}

async fn done(
    State(shared): State<Arc<Shared>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Option<Json<DoneBody>>,
) -> Response {
    if let Err(status) = shared.authorize(&headers, peer_ip(addr)) {
        return status.into_response();
    }
    let received = body.map(|Json(body)| body.received).unwrap_or_default();
    shared
        .stop
        .send_replace(Some(StopReason::Completed(received)));
    StatusCode::NO_CONTENT.into_response()
}

pub async fn start(config: SendConfig, emit: Emit<SendEvent>) -> std::io::Result<RunningSend> {
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
    let port = listener.local_addr()?.port();
    let (stop, mut stop_rx) = watch::channel(None);

    let shared = Arc::new(Shared {
        session_id: config.session_id,
        progress: Mutex::new(Progress {
            served: vec![false; config.files.len()],
            ..Progress::default()
        }),
        token: config.token,
        device: config.device,
        files: config.files,
        stop: stop.clone(),
        emit: emit.clone(),
    });

    let router = Router::new()
        .route("/v1/manifest", get(manifest))
        .route("/v1/files/{id}", get(file))
        .route("/v1/done", post(done))
        .with_state(shared.clone());

    let mut shutdown_rx = stop.subscribe();
    let mut server = tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            let _ = shutdown_rx.wait_for(Option::is_some).await;
        })
        .await;
    });

    let ttl = config.ttl;
    let timer_stop = stop.clone();
    let done = tokio::spawn(async move {
        let reason = tokio::select! {
            changed = stop_rx.wait_for(Option::is_some) => {
                changed.ok().and_then(|value| *value).unwrap_or(StopReason::Cancelled)
            }
            _ = tokio::time::sleep(ttl) => {
                timer_stop.send_replace(Some(StopReason::Expired));
                StopReason::Expired
            }
        };
        if tokio::time::timeout(SHUTDOWN_GRACE, &mut server)
            .await
            .is_err()
        {
            server.abort();
        }
        let state = match reason {
            StopReason::Completed(_) => SendState::Completed,
            StopReason::Expired => SendState::Expired,
            StopReason::Cancelled => SendState::Cancelled,
            StopReason::Blocked => SendState::Blocked,
        };
        emit(shared.event(state));
        reason
    });

    Ok(RunningSend { port, stop, done })
}
