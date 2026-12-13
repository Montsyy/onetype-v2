use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};

use if_addrs::{IfAddr, IfOperStatus};

use super::protocol::{is_cgnat, is_lan_ipv4};

#[derive(Debug, Clone)]
pub struct LocalAddr {
    pub ip: Ipv4Addr,
    pub netmask: Ipv4Addr,
    pub broadcast: Ipv4Addr,
    pub score: i32,
}

impl LocalAddr {
    fn contains(&self, ip: Ipv4Addr) -> bool {
        let mask = u32::from(self.netmask);
        mask != 0 && (u32::from(self.ip) & mask) == (u32::from(ip) & mask)
    }
}

const GOOD_PREFIXES: [&str; 7] = ["wlan", "swlan", "ap", "softap", "eth", "en", "wl"];
const GOOD_WORDS: [&str; 4] = ["wi-fi", "wifi", "wireless", "ethernet"];
const BAD_PREFIXES: [&str; 15] = [
    "docker", "br-", "veth", "virbr", "lxc", "tun", "tap", "utun", "rmnet", "ccmni", "pdp", "wg",
    "dummy", "p2p", "zt",
];
const BAD_WORDS: [&str; 10] = [
    "vethernet",
    "virtualbox",
    "vmware",
    "hyper-v",
    "wsl",
    "bluetooth",
    "tailscale",
    "zerotier",
    "loopback",
    "vpn",
];

fn score(name: &str, ip: Ipv4Addr, primary: bool) -> i32 {
    let lower = name.to_ascii_lowercase();
    let mut value = 0;
    if ip.is_private() {
        value += 50;
    } else if is_cgnat(ip) {
        value -= 20;
    } else {
        value -= 60;
    }
    if primary {
        value += 30;
    }
    let bad = BAD_PREFIXES.iter().any(|p| lower.starts_with(p))
        || BAD_WORDS.iter().any(|w| lower.contains(w));
    let good = GOOD_PREFIXES.iter().any(|p| lower.starts_with(p))
        || GOOD_WORDS.iter().any(|w| lower.contains(w));
    if bad {
        value -= 40;
    } else if good {
        value += 20;
    }
    value
}

fn directed_broadcast(ip: Ipv4Addr, netmask: Ipv4Addr) -> Ipv4Addr {
    Ipv4Addr::from(u32::from(ip) | !u32::from(netmask))
}

fn primary_ipv4() -> Option<Ipv4Addr> {
    if let Ok(IpAddr::V4(ip)) = local_ip_address::local_ip() {
        if !ip.is_unspecified() && !ip.is_loopback() {
            return Some(ip);
        }
    }
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() && !ip.is_loopback() => Some(ip),
        _ => None,
    }
}

pub fn local_addrs() -> Vec<LocalAddr> {
    let primary = primary_ipv4();
    let mut list: Vec<LocalAddr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|iface| iface.oper_status != IfOperStatus::Down)
        .filter_map(|iface| {
            let IfAddr::V4(v4) = &iface.addr else {
                return None;
            };
            let ip = v4.ip;
            if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_multicast() {
                return None;
            }
            let broadcast = v4
                .broadcast
                .unwrap_or_else(|| directed_broadcast(ip, v4.netmask));
            Some(LocalAddr {
                ip,
                netmask: v4.netmask,
                broadcast,
                score: score(&iface.name, ip, primary == Some(ip)),
            })
        })
        .collect();

    if let Some(ip) = primary {
        if !list.iter().any(|addr| addr.ip == ip) {
            list.push(LocalAddr {
                ip,
                netmask: Ipv4Addr::BROADCAST,
                broadcast: Ipv4Addr::BROADCAST,
                score: score("", ip, true),
            });
        }
    }

    list.sort_by(|a, b| b.score.cmp(&a.score).then(a.ip.cmp(&b.ip)));
    let mut seen = HashSet::new();
    list.retain(|addr| seen.insert(addr.ip));
    list
}

pub fn is_local_peer(ip: IpAddr, addrs: &[LocalAddr]) -> bool {
    let v4 = match ip {
        IpAddr::V4(v4) => v4,
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => v4,
            None => return false,
        },
    };
    if v4.is_unspecified() || v4.is_multicast() || v4.is_broadcast() {
        return false;
    }
    is_lan_ipv4(v4) || addrs.iter().any(|addr| addr.contains(v4))
}

pub fn broadcast_targets(addrs: &[LocalAddr]) -> Vec<Ipv4Addr> {
    let mut targets = vec![Ipv4Addr::BROADCAST];
    for addr in addrs {
        if !targets.contains(&addr.broadcast) {
            targets.push(addr.broadcast);
        }
    }
    targets.push(Ipv4Addr::LOCALHOST);
    targets
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoring_prefers_wifi() {
        let wifi = score("wlan0", Ipv4Addr::new(192, 168, 1, 5), false);
        let docker = score("docker0", Ipv4Addr::new(172, 17, 0, 1), false);
        let vethernet = score("vEthernet (WSL)", Ipv4Addr::new(172, 28, 0, 1), false);
        let ethernet = score("Ethernet", Ipv4Addr::new(192, 168, 0, 2), false);
        let mobile = score("rmnet_data0", Ipv4Addr::new(100, 80, 1, 1), false);
        assert!(wifi > docker);
        assert!(ethernet > vethernet);
        assert!(wifi > mobile);
        let local = [LocalAddr {
            ip: Ipv4Addr::new(203, 0, 113, 20),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            broadcast: Ipv4Addr::new(203, 0, 113, 255),
            score: 0,
        }];
        assert!(is_local_peer(
            IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7)),
            &local
        ));
        assert!(is_local_peer(
            IpAddr::V4(Ipv4Addr::new(192, 168, 4, 1)),
            &local
        ));
        assert!(!is_local_peer(
            IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
            &local
        ));
        assert!(!is_local_peer(IpAddr::V4(Ipv4Addr::BROADCAST), &local));
        assert_eq!(
            directed_broadcast(
                Ipv4Addr::new(192, 168, 1, 5),
                Ipv4Addr::new(255, 255, 255, 0)
            ),
            Ipv4Addr::new(192, 168, 1, 255)
        );
    }
}
