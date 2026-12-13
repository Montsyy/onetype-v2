use std::fs;

use super::*;
use crate::library::temp_root;

fn node(label: &str, name: &str) -> (Arc<Inner>, PathBuf) {
    let inner = Arc::new(Inner::default());
    let root = temp_root(label);
    fs::create_dir_all(root.join(".onetype")).unwrap();
    lock(&inner.store).id = random_hex(16);
    *lock(&inner.name) = name.to_string();
    *lock(&inner.test_root) = Some(root.clone());
    (inner, root)
}

async fn serve(inner: &Arc<Inner>) -> String {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let router = server::router(inner.clone());
    tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });
    addr
}

fn host(inner: &Inner, code: &str) {
    *lock(&inner.pairing) = Some(Pairing {
        code: code.to_string(),
        expires: now_ms() + PAIR_TTL_MS,
        attempts: PAIR_ATTEMPTS,
        staged: None,
    });
}

#[tokio::test]
async fn pairs_and_syncs_over_http() {
    let (a, root_a) = node("peers-a", "Laptop");
    let (b, root_b) = node("peers-b", "Ponsel");
    let addr_b = serve(&b).await;
    let offer = discovery::Offer {
        id: b.self_id(),
        pairing: true,
        addr: addr_b.clone(),
    };
    assert!(join(&a, &offer, "123456", 1).await.is_err());
    assert!(a.device(&b.self_id()).is_none());
    host(&b, "123456");
    assert!(join(&a, &offer, "654321", 1).await.is_err());
    assert!(b.device(&a.self_id()).is_none());
    let device = join(&a, &offer, "123456", 1).await.unwrap();
    assert_eq!(device.name, "Ponsel");
    let trusted = b.device(&a.self_id()).unwrap();
    assert_eq!(trusted.name, "Laptop");
    assert_eq!(trusted.secret, a.device(&b.self_id()).unwrap().secret);
    assert!(!b.pairing_active());

    let peer = Peer {
        addr: addr_b.clone(),
        self_id: a.self_id(),
        secret: vec![1; 32],
    };
    assert!(peer
        .ok(Method::GET, "/v2/sync/manifest", Vec::new())
        .await
        .is_err());

    fs::write(root_a.join("same.md"), "sama").unwrap();
    fs::write(root_b.join("same.md"), "sama").unwrap();
    fs::write(root_a.join("dari-a.md"), "A").unwrap();
    fs::create_dir_all(root_b.join("Kuliah")).unwrap();
    fs::write(root_b.join("Kuliah/dari-b.md"), "B").unwrap();
    fs::write(root_a.join("bentrok.md"), "versi A").unwrap();
    fs::write(root_b.join("bentrok.md"), "versi B").unwrap();
    fs::write(root_a.join("baris.md"), "x\r\ny").unwrap();
    fs::write(root_b.join("baris.md"), "x\ny").unwrap();

    let preview = plan_sync(&a, b.self_id()).await.unwrap();
    assert_eq!(preview.device, "Ponsel");
    assert_eq!(preview.pull, 1);
    assert_eq!(preview.push, 2);
    assert_eq!(preview.same, 1);
    assert_eq!(preview.conflicts.len(), 1);
    assert_eq!(preview.conflicts[0].original, "bentrok.md");
    let summary = apply_sync(
        &a,
        preview.plan_id,
        vec![SyncChoice {
            id: 0,
            action: Resolution::KeepBoth,
        }],
    )
    .await
    .unwrap();
    assert_eq!(summary.failed, 0);
    assert_eq!(summary.copies, 1);
    assert_eq!(
        fs::read_to_string(root_a.join("Kuliah/dari-b.md")).unwrap(),
        "B"
    );
    assert_eq!(fs::read_to_string(root_b.join("dari-a.md")).unwrap(), "A");
    assert_eq!(
        fs::read_to_string(root_b.join("bentrok.md")).unwrap(),
        "versi A"
    );
    assert_eq!(
        fs::read_to_string(root_a.join("bentrok (Ponsel).md")).unwrap(),
        "versi B"
    );
    assert_eq!(
        fs::read_to_string(root_b.join("bentrok (Ponsel).md")).unwrap(),
        "versi B"
    );
    assert_eq!(
        fs::read_to_string(root_b.join("baris.md")).unwrap(),
        "x\r\ny"
    );
    assert_eq!(
        sync::load_base(&root_a, &b.self_id()),
        sync::load_base(&root_b, &a.self_id())
    );

    fs::remove_file(root_a.join("dari-a.md")).unwrap();
    fs::write(root_b.join("same.md"), "diubah B").unwrap();
    let preview = plan_sync(&a, b.self_id()).await.unwrap();
    assert_eq!(
        (preview.pull, preview.delete_remote, preview.push),
        (1, 1, 0)
    );
    assert!(preview.conflicts.is_empty());
    apply_sync(&a, preview.plan_id, Vec::new()).await.unwrap();
    assert!(!root_b.join("dari-a.md").exists());
    assert_eq!(
        fs::read_to_string(root_a.join("same.md")).unwrap(),
        "diubah B"
    );

    {
        let mut store = lock(&b.store);
        store.device_mut(&a.self_id()).unwrap().sync = false;
    }
    assert!(plan_sync(&a, b.self_id()).await.is_err());

    let peer = reach(&a, &b.self_id()).await.unwrap();
    let reply: serde_json::Value = peer
        .json(Method::POST, "/v2/inbox?name=Kiriman.md", b"isi".to_vec())
        .await
        .unwrap();
    assert_eq!(reply["status"], "saved");
    assert_eq!(
        fs::read_to_string(root_b.join("Kiriman.md")).unwrap(),
        "isi"
    );
    let reply: serde_json::Value = peer
        .json(Method::POST, "/v2/inbox?name=Kiriman.md", b"isi".to_vec())
        .await
        .unwrap();
    assert_eq!(reply["status"], "same");

    peer.ok(Method::POST, "/v2/unpair", Vec::new())
        .await
        .unwrap();
    assert!(b.device(&a.self_id()).is_none());
    assert!(peer
        .ok(Method::GET, "/v2/sync/manifest", Vec::new())
        .await
        .is_err());
    let _ = fs::remove_dir_all(&root_a);
    let _ = fs::remove_dir_all(&root_b);
}

#[test]
fn inbox_saves_unique_names() {
    let root = temp_root("peers-inbox");
    assert_eq!(
        save_inbox(&root, "a.md", b"1").unwrap(),
        ("a.md".to_string(), "saved")
    );
    assert_eq!(
        save_inbox(&root, "a.md", b"1").unwrap(),
        ("a.md".to_string(), "same")
    );
    assert_eq!(
        save_inbox(&root, "../a.md", b"2").unwrap(),
        ("a 2.md".to_string(), "saved")
    );
    assert!(save_inbox(&root, "x.md", &vec![0; MAX_INBOX_FILE + 1]).is_err());
    let _ = fs::remove_dir_all(&root);
}
