use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

pub const DEVICE_HEADER: &str = "x-ot-device";
pub const TIME_HEADER: &str = "x-ot-time";
pub const NONCE_HEADER: &str = "x-ot-nonce";
pub const SIG_HEADER: &str = "x-ot-sig";
pub const MAX_SKEW_MS: u64 = 5 * 60 * 1000;

pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || text.len() > 4096 {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(text.get(index..index + 2)?, 16).ok())
        .collect()
}

pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    rand::rng().fill_bytes(&mut buffer);
    hex(&buffer)
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

pub fn mac(key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("hmac accepts any key length");
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            mac.update(b"\n");
        }
        mac.update(part);
    }
    mac.finalize().into_bytes().to_vec()
}

pub fn mac_matches(key: &[u8], parts: &[&[u8]], given_hex: &str) -> bool {
    let Some(given) = unhex(given_hex) else {
        return false;
    };
    let mut mac = HmacSha256::new_from_slice(key).expect("hmac accepts any key length");
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            mac.update(b"\n");
        }
        mac.update(part);
    }
    mac.verify_slice(&given).is_ok()
}

pub fn request_parts<'a>(
    method: &'a str,
    path: &'a str,
    time: &'a str,
    nonce: &'a str,
    body_hash: &'a str,
) -> [&'a [u8]; 6] {
    [
        b"onetype-req-v1",
        method.as_bytes(),
        path.as_bytes(),
        time.as_bytes(),
        nonce.as_bytes(),
        body_hash.as_bytes(),
    ]
}

pub fn response_parts<'a>(nonce: &'a str, status: &'a str, body_hash: &'a str) -> [&'a [u8]; 4] {
    [
        b"onetype-res-v1",
        nonce.as_bytes(),
        status.as_bytes(),
        body_hash.as_bytes(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_mac() {
        assert_eq!(hex(&[0, 15, 255]), "000fff");
        assert_eq!(unhex("000fff").unwrap(), vec![0, 15, 255]);
        assert!(unhex("abc").is_none());
        assert!(unhex("zz").is_none());
        let key = b"rahasia";
        let parts = request_parts("GET", "/v2/x", "1", "n", "h");
        let sig = hex(&mac(key, &parts));
        assert!(mac_matches(key, &parts, &sig));
        assert!(!mac_matches(b"lain", &parts, &sig));
        assert!(!mac_matches(
            key,
            &request_parts("GET", "/v2/y", "1", "n", "h"),
            &sig
        ));
        assert_eq!(random_hex(16).len(), 32);
        assert_eq!(sha256_hex(b"").len(), 64);
    }
}
