use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use tokio::net::UdpSocket;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;

use super::network::{broadcast_targets, is_local_peer, local_addrs};
use super::protocol::{
    DiscoverOffer, DiscoverQuery, DISCOVERY_PORT, DISCOVER_OFFER, DISCOVER_QUERY, PROTOCOL_VERSION,
    SERVICE_TYPE,
};

struct DaemonGuard(ServiceDaemon);

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        let _ = self.0.shutdown();
    }
}

pub struct Advertiser {
    mdns: Option<(DaemonGuard, String)>,
    udp: Option<JoinHandle<()>>,
}

impl Advertiser {
    pub async fn start(session: u64, port: u16, device: &str, ips: &[Ipv4Addr]) -> Self {
        Self {
            mdns: register_mdns(session, port, device, ips),
            udp: spawn_udp_responder(DISCOVERY_PORT, port, device.to_string()).await,
        }
    }

    pub fn stop(self) {
        if let Some(handle) = self.udp {
            handle.abort();
        }
        if let Some((daemon, fullname)) = self.mdns {
            let _ = daemon.0.unregister(&fullname);
        }
    }
}

fn register_mdns(
    session: u64,
    port: u16,
    device: &str,
    ips: &[Ipv4Addr],
) -> Option<(DaemonGuard, String)> {
    if ips.is_empty() {
        return None;
    }
    let daemon = DaemonGuard(ServiceDaemon::new().ok()?);
    let id = format!("{:08x}", session & 0xffff_ffff);
    let instance = format!("OneType-{id}");
    let host = format!("onetype-{id}.local.");
    let addrs: Vec<IpAddr> = ips.iter().copied().map(IpAddr::V4).collect();
    let version = PROTOCOL_VERSION.to_string();
    let properties = [("v", version.as_str()), ("name", device)];
    let info = ServiceInfo::new(
        SERVICE_TYPE,
        &instance,
        &host,
        &addrs[..],
        port,
        &properties[..],
    )
    .ok()?;
    let fullname = info.get_fullname().to_string();
    daemon.0.register(info).ok()?;
    Some((daemon, fullname))
}

pub async fn spawn_udp_responder(
    listen_port: u16,
    http_port: u16,
    device: String,
) -> Option<JoinHandle<()>> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, listen_port))
        .await
        .ok()?;
    let _ = socket.set_broadcast(true);
    let local = local_addrs();
    let reply = serde_json::to_vec(&DiscoverOffer {
        t: DISCOVER_OFFER.to_string(),
        v: PROTOCOL_VERSION,
        port: http_port,
        name: device,
    })
    .ok()?;

    Some(tokio::spawn(async move {
        let mut buf = [0u8; 512];
        loop {
            let (len, from) = match socket.recv_from(&mut buf).await {
                Ok(received) => received,
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
            };
            if !is_local_peer(from.ip(), &local) {
                continue;
            }
            let Ok(query) = serde_json::from_slice::<DiscoverQuery>(&buf[..len]) else {
                continue;
            };
            if query.t == DISCOVER_QUERY && query.v == PROTOCOL_VERSION {
                let _ = socket.send_to(&reply, from).await;
            }
        }
    }))
}

pub fn spawn_browse(tx: UnboundedSender<SocketAddr>) -> Vec<JoinHandle<()>> {
    vec![
        tokio::spawn(udp_browse(DISCOVERY_PORT, tx.clone())),
        tokio::spawn(mdns_browse(tx)),
    ]
}

pub async fn udp_browse(target_port: u16, tx: UnboundedSender<SocketAddr>) {
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await else {
        return;
    };
    let _ = socket.set_broadcast(true);
    let Ok(query) = serde_json::to_vec(&DiscoverQuery {
        t: DISCOVER_QUERY.to_string(),
        v: PROTOCOL_VERSION,
    }) else {
        return;
    };
    let local = local_addrs();
    let targets = broadcast_targets(&local);
    let mut ticker = tokio::time::interval(Duration::from_millis(900));
    let mut buf = [0u8; 1024];

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                for target in &targets {
                    let _ = socket.send_to(&query, (*target, target_port)).await;
                }
            }
            received = socket.recv_from(&mut buf) => {
                let Ok((len, from)) = received else { continue };
                let Ok(offer) = serde_json::from_slice::<DiscoverOffer>(&buf[..len]) else { continue };
                if offer.t != DISCOVER_OFFER || offer.v != PROTOCOL_VERSION || !is_local_peer(from.ip(), &local) {
                    continue;
                }
                if tx.send(SocketAddr::new(from.ip(), offer.port)).is_err() {
                    return;
                }
            }
            _ = tx.closed() => return,
        }
    }
}

async fn mdns_browse(tx: UnboundedSender<SocketAddr>) {
    let Ok(daemon) = ServiceDaemon::new() else {
        return;
    };
    let daemon = DaemonGuard(daemon);
    let Ok(events) = daemon.0.browse(SERVICE_TYPE) else {
        return;
    };
    let local = local_addrs();
    loop {
        tokio::select! {
            event = events.recv_async() => {
                let Ok(event) = event else { return };
                if let ServiceEvent::ServiceResolved(info) = event {
                    for ip in info.get_addresses_v4() {
                        let addr = SocketAddr::new(IpAddr::V4(ip), info.get_port());
                        if is_local_peer(addr.ip(), &local) && tx.send(addr).is_err() {
                            return;
                        }
                    }
                }
            }
            _ = tx.closed() => return,
        }
    }
}
