use std::time::Duration;

use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;

use super::auth::{
    hex, mac, mac_matches, random_hex, request_parts, response_parts, sha256_hex, DEVICE_HEADER,
    NONCE_HEADER, SIG_HEADER, TIME_HEADER,
};
use crate::error::{AppError, AppResult};
use crate::i18n::pick;
use crate::library::now_ms;

pub fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub struct Peer {
    pub addr: String,
    pub self_id: String,
    pub secret: Vec<u8>,
}

fn http() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(120))
        .no_proxy()
        .build()
        .map_err(|error| AppError::transfer(error.to_string()))
}

pub fn unreachable() -> AppError {
    AppError::transfer(pick(
        "Perangkat tidak bisa dihubungi. Pastikan OneType terbuka di perangkat itu dan keduanya di jaringan yang sama.",
        "The device cannot be reached. Make sure OneType is open on it and both are on the same network.",
    ))
}

pub fn rejected(status: StatusCode) -> AppError {
    match status {
        StatusCode::UNAUTHORIZED => AppError::transfer(pick(
            "Perangkat itu tidak lagi mempercayai perangkat ini. Pasangkan ulang.",
            "That device no longer trusts this one. Pair them again.",
        )),
        StatusCode::FORBIDDEN => AppError::transfer(pick(
            "Sinkronisasi dimatikan di perangkat itu.",
            "Sync is turned off on that device.",
        )),
        StatusCode::CONFLICT => AppError::transfer(pick(
            "File berubah di perangkat lain saat sinkronisasi.",
            "A file changed on the other device during sync.",
        )),
        StatusCode::PRECONDITION_FAILED => AppError::transfer(pick(
            "Perangkat itu belum memilih folder penyimpanan.",
            "That device has not chosen a storage folder yet.",
        )),
        other => AppError::transfer(format!("HTTP {}", other.as_u16())),
    }
}

impl Peer {
    pub async fn call(
        &self,
        method: Method,
        path: &str,
        body: Vec<u8>,
    ) -> AppResult<(StatusCode, Vec<u8>)> {
        let time = now_ms().to_string();
        let nonce = random_hex(16);
        let body_hash = sha256_hex(&body);
        let signature = hex(&mac(
            &self.secret,
            &request_parts(method.as_str(), path, &time, &nonce, &body_hash),
        ));
        let response = http()?
            .request(method, format!("http://{}{}", self.addr, path))
            .header(DEVICE_HEADER, &self.self_id)
            .header(TIME_HEADER, &time)
            .header(NONCE_HEADER, &nonce)
            .header(SIG_HEADER, signature)
            .body(body)
            .send()
            .await
            .map_err(|_| unreachable())?;
        let status = response.status();
        let given = response
            .headers()
            .get(SIG_HEADER)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let data = response.bytes().await.map_err(|_| unreachable())?.to_vec();
        if status == StatusCode::UNAUTHORIZED {
            return Err(rejected(status));
        }
        let data_hash = sha256_hex(&data);
        let parts = response_parts(&nonce, status.as_str(), &data_hash);
        if !mac_matches(&self.secret, &parts, &given) {
            return Err(AppError::transfer(pick(
                "Balasan perangkat tidak terverifikasi.",
                "The device reply could not be verified.",
            )));
        }
        Ok((status, data))
    }

    pub async fn ok(&self, method: Method, path: &str, body: Vec<u8>) -> AppResult<Vec<u8>> {
        let (status, data) = self.call(method, path, body).await?;
        if !status.is_success() {
            return Err(rejected(status));
        }
        Ok(data)
    }

    pub async fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Vec<u8>,
    ) -> AppResult<T> {
        let data = self.ok(method, path, body).await?;
        serde_json::from_slice(&data).map_err(|error| AppError::transfer(error.to_string()))
    }
}

pub async fn post_json<B: serde::Serialize, T: DeserializeOwned>(
    addr: &str,
    path: &str,
    body: &B,
) -> AppResult<(StatusCode, Option<T>)> {
    let response = http()?
        .post(format!("http://{addr}{path}"))
        .json(body)
        .send()
        .await
        .map_err(|_| unreachable())?;
    let status = response.status();
    if !status.is_success() {
        return Ok((status, None));
    }
    let value = response.json::<T>().await.map_err(|_| unreachable())?;
    Ok((status, Some(value)))
}

pub async fn get_json<T: DeserializeOwned>(addr: &str, path: &str) -> Option<T> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_millis(1500))
        .timeout(Duration::from_secs(3))
        .no_proxy()
        .build()
        .ok()?;
    client
        .get(format!("http://{addr}{path}"))
        .send()
        .await
        .ok()?
        .json::<T>()
        .await
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_query_values() {
        assert_eq!(encode("Kuliah/Bab 1.md"), "Kuliah%2FBab%201.md");
        assert_eq!(encode("é"), "%C3%A9");
    }
}
