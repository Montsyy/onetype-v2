use std::net::Ipv4Addr;

use rand::Rng;
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;
pub const TOKEN_HEADER: &str = "x-onetype-token";
pub const DISCOVERY_PORT: u16 = 47231;
pub const SERVICE_TYPE: &str = "_onetype._tcp.local.";
pub const DISCOVER_QUERY: &str = "onetype-discover";
pub const DISCOVER_OFFER: &str = "onetype-offer";
pub const MAX_FILES: usize = 100;
pub const MAX_FILE_SIZE: u64 = 10 * 1024 * 1024;
pub const MAX_TOTAL_SIZE: u64 = 50 * 1024 * 1024;
pub const MAX_NAME_CHARS: usize = 120;
pub const MAX_FOLDER_DEPTH: usize = 8;

const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFile {
    pub id: usize,
    pub name: String,
    #[serde(default)]
    pub folder: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub v: u32,
    pub sender: String,
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoverQuery {
    pub t: String,
    pub v: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoverOffer {
    pub t: String,
    pub v: u32,
    pub port: u16,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoneBody {
    pub received: usize,
}

pub fn generate_code() -> String {
    format!("{:06}", rand::rng().random_range(0..1_000_000u32))
}

pub fn normalize_code(raw: &str) -> Option<String> {
    let digits: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    let valid = (4..=8).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit());
    valid.then_some(digits)
}

pub fn token_matches(expected: &str, given: &str) -> bool {
    let (a, b) = (expected.as_bytes(), given.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn is_cgnat(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (b & 0xC0) == 64
}

pub fn is_lan_ipv4(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_loopback() || ip.is_link_local() || is_cgnat(ip)
}

pub fn note_extension(name: &str) -> Option<&'static str> {
    let (base, ext) = name.rsplit_once('.')?;
    if base.is_empty() {
        return None;
    }
    match ext.to_ascii_lowercase().as_str() {
        "md" => Some("md"),
        "txt" => Some("txt"),
        _ => None,
    }
}

pub fn sanitize_device_name(raw: &str) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).take(40).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "OneType".to_string()
    } else {
        trimmed.to_string()
    }
}

fn trim_name(value: &str) -> &str {
    value
        .trim()
        .trim_start_matches(['.', ' '])
        .trim_end_matches(['.', ' '])
}

fn replace_invalid(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

fn guard_reserved(base: String) -> String {
    let stem = base
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if RESERVED_NAMES.contains(&stem.as_str()) {
        format!("_{base}")
    } else {
        base
    }
}

pub fn sanitize_component(raw: &str) -> Option<String> {
    let replaced = replace_invalid(raw);
    let limited: String = trim_name(&replaced).chars().take(MAX_NAME_CHARS).collect();
    let trimmed = trim_name(&limited);
    (!trimmed.is_empty()).then(|| guard_reserved(trimmed.to_string()))
}

pub fn sanitize_folder(raw: &str) -> Vec<String> {
    raw.split(['/', '\\'])
        .filter(|part| !matches!(part.trim(), "" | "." | ".."))
        .filter_map(sanitize_component)
        .take(MAX_FOLDER_DEPTH)
        .collect()
}

pub fn sanitize_file_name(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let replaced = replace_invalid(last);
    let cleaned = trim_name(&replaced);

    let (base, ext) = match note_extension(cleaned) {
        Some(ext) => (&cleaned[..cleaned.len() - ext.len() - 1], ext),
        None => (cleaned, "txt"),
    };

    let mut base: String = trim_name(base).chars().take(MAX_NAME_CHARS).collect();
    base = trim_name(&base).to_string();
    if base.is_empty() {
        base = "Catatan".to_string();
    }
    format!("{}.{ext}", guard_reserved(base))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        let code = generate_code();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(normalize_code(" 123 456 ").as_deref(), Some("123456"));
        assert_eq!(normalize_code("123-456").as_deref(), Some("123456"));
        assert_eq!(normalize_code("12a456"), None);
        assert_eq!(normalize_code("12"), None);
        assert!(token_matches("123456", "123456"));
        assert!(!token_matches("123456", "123457"));
        assert!(!token_matches("123456", "12345"));
    }

    #[test]
    fn lan_ranges() {
        assert!(is_lan_ipv4(Ipv4Addr::new(192, 168, 1, 2)));
        assert!(is_lan_ipv4(Ipv4Addr::new(10, 0, 0, 1)));
        assert!(is_lan_ipv4(Ipv4Addr::new(172, 20, 0, 1)));
        assert!(is_lan_ipv4(Ipv4Addr::new(100, 72, 1, 1)));
        assert!(!is_lan_ipv4(Ipv4Addr::new(8, 8, 8, 8)));
        assert!(!is_lan_ipv4(Ipv4Addr::new(100, 128, 0, 1)));
    }

    #[test]
    fn file_names() {
        assert_eq!(sanitize_file_name("Catatan.md"), "Catatan.md");
        assert_eq!(sanitize_file_name("Notes.MD"), "Notes.md");
        assert_eq!(sanitize_file_name("../../etc/passwd"), "passwd.txt");
        assert_eq!(sanitize_file_name("C:\\Windows\\evil.exe"), "evil.exe.txt");
        assert_eq!(sanitize_file_name(".hidden.md"), "hidden.md");
        assert_eq!(sanitize_file_name("a<b>:c?.txt"), "a_b__c_.txt");
        assert_eq!(sanitize_file_name("CON.md"), "_CON.md");
        assert_eq!(sanitize_file_name("con.backup.txt"), "_con.backup.txt");
        assert_eq!(sanitize_file_name(".md"), "md.txt");
        assert_eq!(sanitize_file_name("   "), "Catatan.txt");
        assert_eq!(sanitize_file_name("judul. .md"), "judul.md");
        let long = "x".repeat(300) + ".md";
        assert_eq!(sanitize_file_name(&long).len(), MAX_NAME_CHARS + 3);
        assert_eq!(note_extension("a.TXT"), Some("txt"));
        assert_eq!(note_extension(".md"), None);
    }

    #[test]
    fn folder_paths() {
        assert_eq!(
            sanitize_folder("Kuliah/Semester 1"),
            ["Kuliah", "Semester 1"]
        );
        assert_eq!(sanitize_folder("../../etc"), ["etc"]);
        assert_eq!(sanitize_folder("a\\..\\b"), ["a", "b"]);
        assert_eq!(sanitize_folder(".git/./x"), ["git", "x"]);
        assert_eq!(sanitize_folder("CON/aux.1"), ["_CON", "_aux.1"]);
        assert_eq!(sanitize_folder("C:/data"), ["C_", "data"]);
        assert!(sanitize_folder("").is_empty());
        assert_eq!(sanitize_folder(&"a/".repeat(20)).len(), MAX_FOLDER_DEPTH);
    }
}
