use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Bytes;
use tokio::sync::{mpsc, watch};

use super::client::{self, ReceiveEvent, ReceiveRequest, ReceiveState};
use super::discovery;
use super::server::{self, OutgoingFile, SendConfig, SendEvent, SendState, StopReason};
use crate::error::AppError;

fn temp_dir(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "onetype-test-{label}-{}-{}",
        std::process::id(),
        rand::random::<u32>()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn outgoing(files: &[(&str, &str)]) -> Vec<OutgoingFile> {
    files
        .iter()
        .map(|(path, body)| {
            let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
            OutgoingFile {
                name: name.to_string(),
                folder: folder.to_string(),
                data: Bytes::from(body.to_string()),
            }
        })
        .collect()
}

fn recorder<T: Send + 'static>() -> (Arc<Mutex<Vec<T>>>, server::Emit<T>) {
    let store = Arc::new(Mutex::new(Vec::new()));
    let sink = store.clone();
    (
        store,
        Arc::new(move |event: T| sink.lock().unwrap().push(event)),
    )
}

async fn start_sender(
    files: &[(&str, &str)],
    token: &str,
    ttl: Duration,
) -> (server::RunningSend, Arc<Mutex<Vec<SendEvent>>>) {
    let (events, emit) = recorder::<SendEvent>();
    let running = server::start(
        SendConfig {
            session_id: 7,
            token: token.to_string(),
            device: "Laptop Uji".to_string(),
            files: outgoing(files),
            ttl,
        },
        emit,
    )
    .await
    .unwrap();
    (running, events)
}

fn request(
    dir: &std::path::Path,
    code: &str,
    port: Option<u16>,
    discovery: bool,
) -> ReceiveRequest {
    ReceiveRequest {
        session_id: 9,
        dir: dir.to_path_buf(),
        code: code.to_string(),
        hosts: vec![std::net::Ipv4Addr::LOCALHOST],
        port,
        discovery,
        search_timeout: Duration::from_secs(3),
    }
}

#[tokio::test]
async fn transfers_files_over_loopback() {
    let dir = temp_dir("direct");
    std::fs::write(dir.join("Catatan.md"), "lama").unwrap();
    let (running, send_events) = start_sender(
        &[
            ("Catatan.md", "# Judul\n\nIsi baru"),
            ("Kuliah/Semester 1/daftar.txt", "satu\ndua"),
        ],
        "123456",
        Duration::from_secs(30),
    )
    .await;
    let (receive_events, emit) = recorder::<ReceiveEvent>();
    let (_cancel, cancel_rx) = watch::channel(false);

    let result = client::receive(
        request(&dir, "123456", Some(running.port), false),
        emit,
        cancel_rx,
    )
    .await
    .unwrap();

    assert_eq!(result.sender, "Laptop Uji");
    let names: Vec<_> = result.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Catatan 2.md", "daftar.txt"]);
    assert_eq!(
        std::fs::read_to_string(dir.join("Catatan.md")).unwrap(),
        "lama"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("Catatan 2.md")).unwrap(),
        "# Judul\n\nIsi baru"
    );
    assert_eq!(result.files[1].folder, "Kuliah/Semester 1");
    assert_eq!(
        std::fs::read_to_string(dir.join("Kuliah").join("Semester 1").join("daftar.txt")).unwrap(),
        "satu\ndua"
    );

    let reason = tokio::time::timeout(Duration::from_secs(5), running.done)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reason, StopReason::Completed(2));

    let states: Vec<_> = send_events
        .lock()
        .unwrap()
        .iter()
        .map(|e| e.state)
        .collect();
    assert_eq!(
        states,
        [
            SendState::Connected,
            SendState::Sending,
            SendState::Sending,
            SendState::Completed
        ]
    );
    let last = send_events.lock().unwrap().last().cloned().unwrap();
    assert_eq!((last.sent, last.total), (2, 2));
    assert_eq!(last.peer.as_deref(), Some("127.0.0.1"));

    let receive_states: Vec<_> = receive_events
        .lock()
        .unwrap()
        .iter()
        .map(|e| e.state)
        .collect();
    assert_eq!(
        receive_states,
        [
            ReceiveState::Searching,
            ReceiveState::Receiving,
            ReceiveState::Receiving,
            ReceiveState::Receiving,
            ReceiveState::Completed
        ]
    );
    std::fs::remove_dir_all(dir).ok();
}

#[tokio::test]
async fn rejects_wrong_code_and_blocks_after_limit() {
    let dir = temp_dir("wrong");
    let (running, send_events) =
        start_sender(&[("a.md", "x")], "111111", Duration::from_secs(30)).await;

    let (_cancel, cancel_rx) = watch::channel(false);
    let (_, emit) = recorder::<ReceiveEvent>();
    let error = client::receive(
        request(&dir, "222222", Some(running.port), false),
        emit,
        cancel_rx,
    )
    .await
    .unwrap_err();
    assert!(matches!(&error, AppError::Transfer(m) if m.starts_with("Kode salah")));

    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    for _ in 0..9 {
        let _ = http
            .get(format!("http://127.0.0.1:{}/v1/manifest", running.port))
            .header("x-onetype-token", "000000")
            .send()
            .await;
    }
    let reason = tokio::time::timeout(Duration::from_secs(5), running.done)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reason, StopReason::Blocked);
    assert_eq!(
        send_events.lock().unwrap().last().map(|e| e.state),
        Some(SendState::Blocked)
    );
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(dir).ok();
}

#[tokio::test]
async fn locks_session_to_first_receiver() {
    let (running, _events) =
        start_sender(&[("a.md", "x")], "333333", Duration::from_secs(30)).await;
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let first = http
        .get(format!("http://127.0.0.1:{}/v1/manifest", running.port))
        .header("x-onetype-token", "333333")
        .send()
        .await
        .unwrap();
    assert_eq!(first.status(), 200);

    let local_ip = super::network::local_addrs().into_iter().next();
    if let Some(addr) = local_ip {
        let other = reqwest::Client::builder()
            .no_proxy()
            .local_address(std::net::IpAddr::V4(addr.ip))
            .build()
            .unwrap()
            .get(format!("http://{}:{}/v1/manifest", addr.ip, running.port))
            .header("x-onetype-token", "333333")
            .send()
            .await
            .unwrap();
        assert_eq!(other.status(), 409);
    }

    let missing = http
        .get(format!("http://127.0.0.1:{}/v1/files/5", running.port))
        .header("x-onetype-token", "333333")
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), 404);

    running.stop.send_replace(Some(StopReason::Cancelled));
    assert_eq!(running.done.await.unwrap(), StopReason::Cancelled);
}

#[tokio::test]
async fn session_expires() {
    let (running, events) =
        start_sender(&[("a.md", "x")], "444444", Duration::from_millis(200)).await;
    let reason = tokio::time::timeout(Duration::from_secs(5), running.done)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reason, StopReason::Expired);
    assert_eq!(
        events.lock().unwrap().last().map(|e| e.state),
        Some(SendState::Expired)
    );
    let refused = reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap()
        .get(format!("http://127.0.0.1:{}/v1/manifest", running.port))
        .header("x-onetype-token", "444444")
        .send()
        .await;
    assert!(refused.is_err());
}

#[tokio::test]
async fn cancel_stops_search() {
    let dir = temp_dir("cancel");
    let (cancel, cancel_rx) = watch::channel(false);
    let (_, emit) = recorder::<ReceiveEvent>();
    let mut req = request(&dir, "555555", None, false);
    req.hosts.clear();
    req.discovery = true;
    req.search_timeout = Duration::from_secs(30);
    let task = tokio::spawn(client::receive(req, emit, cancel_rx));
    tokio::time::sleep(Duration::from_millis(300)).await;
    cancel.send_replace(true);
    let result = tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(result, Err(AppError::Cancelled)));
    std::fs::remove_dir_all(dir).ok();
}

#[tokio::test]
async fn udp_discovery_finds_sender() {
    let listen_port = 40000 + (rand::random::<u16>() % 20000);
    let responder = discovery::spawn_udp_responder(listen_port, 5555, "Ponsel Uji".to_string())
        .await
        .expect("bind responder");
    let (tx, mut rx) = mpsc::unbounded_channel();
    let browser = tokio::spawn(discovery::udp_browse(listen_port, tx));
    let found = tokio::time::timeout(Duration::from_secs(3), rx.recv())
        .await
        .expect("discovery timeout")
        .expect("candidate");
    assert_eq!(found.port(), 5555);
    browser.abort();
    responder.abort();
}

#[tokio::test]
async fn save_unique_never_overwrites() {
    let dir = temp_dir("unique");
    let first = client::save_unique(&dir, "", "../Rahasia.MD", b"1")
        .await
        .unwrap();
    let second = client::save_unique(&dir, "", "Rahasia.md", b"2")
        .await
        .unwrap();
    let third = client::save_unique(&dir, "", "skrip.sh", b"3")
        .await
        .unwrap();
    let nested = client::save_unique(&dir, "../../luar/..", "x.md", b"4")
        .await
        .unwrap();
    assert_eq!(nested.folder, "luar");
    assert!(dir.join("luar").join("x.md").is_file());
    assert_eq!(first.name, "Rahasia.md");
    assert_eq!(second.name, "Rahasia 2.md");
    assert_eq!(third.name, "skrip.sh.txt");
    assert_eq!(
        std::fs::read_to_string(dir.join("Rahasia.md")).unwrap(),
        "1"
    );
    std::fs::remove_dir_all(dir).ok();
}
