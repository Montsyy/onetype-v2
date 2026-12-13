use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};
use tokio::net::UdpSocket;
use tokio::task::JoinHandle;

use super::server::Hello;
use super::{client, Inner, PEER_DISCOVERY_PORT, PROTOCOL, SERVICE_TYPE};
use crate::transfer::network::{broadcast_targets, is_local_peer, local_addrs};

const QUERY: &str = "onetype-peer-query";
const OFFER: &str = "onetype-peer";

#[derive(Debug, Serialize, Deserialize)]
struct Query {
    t: String,
    v: u32,
}

#[derive(Debug, Serialize, Deserialize)]
struct WireOffer {
    t: String,
    v: u32,
    id: String,
    name: String,
    port: u16,
    pairing: bool,
}

#[derive(Debug, Clone)]
pub struct Offer {
    pub id: String,
    pub pairing: bool,
    pub addr: String,
}

pub struct Registration {
    daemon: ServiceDaemon,
    fullname: String,
}

impl Registration {
    pub fn stop(self) {
        let _ = self.daemon.unregister(&self.fullname);
        let _ = self.daemon.shutdown();
    }
}

pub fn register(id: &str, name: &str, port: u16) -> Option<Registration> {
    let ips: Vec<IpAddr> = local_addrs()
        .iter()
        .map(|addr| IpAddr::V4(addr.ip))
        .collect();
    if ips.is_empty() {
        return None;
    }
    let daemon = ServiceDaemon::new().ok()?;
    let short = id.get(..8).unwrap_or(id);
    let instance = format!("OneType-{short}");
    let host = format!("onetype-peer-{short}.local.");
    let version = PROTOCOL.to_string();
    let properties = [("v", version.as_str()), ("id", id), ("name", name)];
    let info = ServiceInfo::new(
        SERVICE_TYPE,
        &instance,
        &host,
        &ips[..],
        port,
        &properties[..],
    )
    .ok()?;
    let fullname = info.get_fullname().to_string();
    if daemon.register(info).is_err() {
        let _ = daemon.shutdown();
        return None;
    }
    Some(Registration { daemon, fullname })
}

pub async fn spawn_responder(inner: Arc<Inner>, port: u16) -> Option<JoinHandle<()>> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PEER_DISCOVERY_PORT))
        .await
        .ok()?;
    let _ = socket.set_broadcast(true);
    let local = local_addrs();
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
            let Ok(query) = serde_json::from_slice::<Query>(&buf[..len]) else {
                continue;
            };
            if query.t != QUERY || query.v != PROTOCOL {
                continue;
            }
            let hello = inner.hello();
            if !hello.pairing && !inner.has_devices() {
                continue;
            }
            let offer = WireOffer {
                t: OFFER.to_string(),
                v: PROTOCOL,
                id: hello.id,
                name: hello.name,
                port,
                pairing: hello.pairing,
            };
            if let Ok(reply) = serde_json::to_vec(&offer) {
                let _ = socket.send_to(&reply, from).await;
            }
        }
    }))
}

async fn udp(duration: Duration, want: Option<&str>) -> HashMap<String, Offer> {
    let mut found = HashMap::new();
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await else {
        return found;
    };
    let _ = socket.set_broadcast(true);
    let Ok(query) = serde_json::to_vec(&Query {
        t: QUERY.to_string(),
        v: PROTOCOL,
    }) else {
        return found;
    };
    let local = local_addrs();
    let mut targets = broadcast_targets(&local);
    targets.push(Ipv4Addr::BROADCAST);
    let deadline = tokio::time::Instant::now() + duration;
    let mut ticker = tokio::time::interval(Duration::from_millis(400));
    let mut buf = [0u8; 1024];
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => return found,
            _ = ticker.tick() => {
                for target in &targets {
                    let _ = socket.send_to(&query, (*target, PEER_DISCOVERY_PORT)).await;
                }
            }
            received = socket.recv_from(&mut buf) => {
                let Ok((len, from)) = received else { continue };
                let Ok(offer) = serde_json::from_slice::<WireOffer>(&buf[..len]) else { continue };
                if offer.t != OFFER || offer.v != PROTOCOL || !is_local_peer(from.ip(), &local) {
                    continue;
                }
                let done = want.is_some_and(|id| id == offer.id);
                found.insert(offer.id.clone(), Offer {
                    id: offer.id,
                    pairing: offer.pairing,
                    addr: SocketAddr::new(from.ip(), offer.port).to_string(),
                });
                if done {
                    return found;
                }
            }
        }
    }
}

async fn mdns(duration: Duration) -> Vec<String> {
    let mut addrs = Vec::new();
    let Ok(daemon) = ServiceDaemon::new() else {
        return addrs;
    };
    let Ok(events) = daemon.browse(SERVICE_TYPE) else {
        let _ = daemon.shutdown();
        return addrs;
    };
    let local = local_addrs();
    let deadline = tokio::time::Instant::now() + duration;
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => break,
            event = events.recv_async() => {
                let Ok(event) = event else { break };
                if let ServiceEvent::ServiceResolved(info) = event {
                    for ip in info.get_addresses_v4() {
                        let addr = SocketAddr::new(IpAddr::V4(ip), info.get_port());
                        if is_local_peer(addr.ip(), &local) {
                            addrs.push(addr.to_string());
                        }
                    }
                }
            }
        }
    }
    let _ = daemon.shutdown();
    addrs
}

pub async fn discover(duration: Duration, want: Option<&str>) -> Vec<Offer> {
    let (mut found, extra) = tokio::join!(udp(duration, want), mdns(duration));
    for addr in extra {
        if found.values().any(|offer| offer.addr == addr) {
            continue;
        }
        if let Some(hello) = client::get_json::<Hello>(&addr, "/v2/hello").await {
            if hello.v == PROTOCOL {
                found.entry(hello.id.clone()).or_insert(Offer {
                    id: hello.id,
                    pairing: hello.pairing,
                    addr,
                });
            }
        }
    }
    found.into_values().collect()
}
