use std::fs;
use std::path::Path;

use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::State;

use crate::error::AppResult;
use crate::library::{self, invalid, text};
use crate::storage::StorageState;

const MAX_IMAGE: u64 = 25 * 1024 * 1024;
const ASSETS: &str = "assets";
pub const ALLOWED: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif"];

pub fn is_image_name(name: &str) -> bool {
    name.rsplit_once('.')
        .filter(|(base, _)| !base.is_empty())
        .map(|(_, ext)| ALLOWED.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedImage {
    pub path: String,
    pub link: String,
    pub name: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub saved: Vec<SavedImage>,
    pub skipped: Vec<String>,
}

fn sniff(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if data.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some("jpg");
    }
    if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        return Some("gif");
    }
    if data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return Some("webp");
    }
    if data.starts_with(b"BM") && data.len() > 26 {
        return Some("bmp");
    }
    if data.len() > 12
        && &data[4..8] == b"ftyp"
        && (&data[8..12] == b"avif" || &data[8..12] == b"avis")
    {
        return Some("avif");
    }
    let head = String::from_utf8_lossy(&data[..data.len().min(512)]).to_lowercase();
    let head = head.trim_start_matches('\u{feff}').trim_start();
    if head.starts_with("<svg") || (head.starts_with("<?xml") && head.contains("<svg")) {
        return Some("svg");
    }
    None
}

fn clean_stem(name: &str) -> String {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = match file.rsplit_once('.') {
        Some((base, ext)) if !base.is_empty() && ext.len() <= 5 => base,
        _ => file,
    };
    let mut out = String::new();
    for ch in stem.chars() {
        let keep = ch.is_alphanumeric() || ch == '-' || ch == '_';
        if keep {
            out.push(ch);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out.trim_matches('-').chars().take(60).collect();
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "gambar".to_string()
    } else {
        out
    }
}

fn extension(name: &str, data: &[u8]) -> Option<String> {
    let sniffed = sniff(data);
    let named = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .filter(|ext| ALLOWED.contains(&ext.as_str()));
    match (named, sniffed) {
        (Some(named), Some(sniffed)) => {
            let same = named == sniffed || (named == "jpeg" && sniffed == "jpg");
            Some(if same { named } else { sniffed.to_string() })
        }
        (Some(named), None) if named == "svg" => None,
        (Some(named), None) => Some(named),
        (None, Some(sniffed)) => Some(sniffed.to_string()),
        (None, None) => None,
    }
}

pub fn save(root: &Path, note: &str, name: &str, data: &[u8]) -> AppResult<SavedImage> {
    let located = library::locate_note(root, note).ok_or_else(|| {
        invalid(
            "Catatan untuk gambar ini tidak ditemukan.",
            "The note for this image was not found.",
        )
    })?;
    if data.is_empty() {
        return Err(invalid("File gambar kosong.", "The image file is empty."));
    }
    if data.len() as u64 > MAX_IMAGE {
        return Err(invalid(
            "Gambar terlalu besar (maksimal 25 MB).",
            "The image is too large (25 MB at most).",
        ));
    }
    let ext = extension(name, data).ok_or_else(|| {
        invalid(
            "Format gambar tidak didukung.",
            "This image format is not supported.",
        )
    })?;
    let dir = located
        .path
        .parent()
        .map(|parent| parent.join(ASSETS))
        .ok_or_else(|| invalid("Folder catatan tidak valid.", "The note folder is invalid."))?;
    fs::create_dir_all(&dir)?;
    let stem = clean_stem(name);
    let mut file = format!("{stem}.{ext}");
    let mut attempt = 2;
    while dir.join(&file).exists() {
        if fs::read(dir.join(&file))
            .map(|existing| existing == data)
            .unwrap_or(false)
        {
            break;
        }
        file = format!("{stem}-{attempt}.{ext}");
        attempt += 1;
        if attempt > 9999 {
            return Err(invalid(
                "Terlalu banyak gambar dengan nama yang sama.",
                "Too many images with the same name.",
            ));
        }
    }
    let path = dir.join(&file);
    if !path.exists() {
        library::write_atomic(&path, data)?;
    }
    Ok(SavedImage {
        path: text(&path),
        link: format!("{ASSETS}/{file}"),
        name: stem,
    })
}

pub fn import(root: &Path, note: &str, sources: &[String]) -> ImportResult {
    let mut result = ImportResult::default();
    for source in sources {
        let path = Path::new(source);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| source.clone());
        let readable = fs::metadata(path)
            .map(|meta| meta.is_file() && meta.len() <= MAX_IMAGE)
            .unwrap_or(false);
        let saved = if readable {
            fs::read(path)
                .ok()
                .and_then(|data| save(root, note, &name, &data).ok())
        } else {
            None
        };
        match saved {
            Some(image) => result.saved.push(image),
            None => result.skipped.push(name),
        }
    }
    result
}

fn header(request: &Request<'_>, key: &str) -> Option<String> {
    let raw = request.headers().get(key)?.to_str().ok()?;
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[tauri::command]
pub async fn image_save(
    state: State<'_, StorageState>,
    request: Request<'_>,
) -> AppResult<SavedImage> {
    let root = library::root(&state)?;
    let InvokeBody::Raw(data) = request.body() else {
        return Err(invalid(
            "Data gambar tidak valid.",
            "The image data is invalid.",
        ));
    };
    let note = header(&request, "x-note")
        .ok_or_else(|| invalid("Catatan tidak valid.", "The note is invalid."))?;
    let name = header(&request, "x-name").unwrap_or_else(|| "gambar.png".to_string());
    let data = data.clone();
    library::blocking(move || save(&root, &note, &name, &data)).await
}

#[tauri::command]
pub async fn image_import(
    state: State<'_, StorageState>,
    note: String,
    sources: Vec<String>,
) -> AppResult<ImportResult> {
    let root = library::root(&state)?;
    library::blocking(move || Ok(import(&root, &note, &sources))).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::temp_root;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n0000";

    #[test]
    fn names_and_formats() {
        assert_eq!(clean_stem("Foto Liburan (1).PNG"), "Foto-Liburan-1");
        assert_eq!(clean_stem("../../x.png"), "x");
        assert_eq!(clean_stem("msf:1234"), "msf-1234");
        assert_eq!(clean_stem("..."), "gambar");
        assert_eq!(
            extension("a.jpeg", &[0xff, 0xd8, 0xff, 0]).as_deref(),
            Some("jpeg")
        );
        assert_eq!(
            extension("a.png", &[0xff, 0xd8, 0xff, 0]).as_deref(),
            Some("jpg")
        );
        assert_eq!(extension("tanpa-ekstensi", PNG).as_deref(), Some("png"));
        assert_eq!(
            extension("logo.svg", b"<svg xmlns='x'></svg>").as_deref(),
            Some("svg")
        );
        assert_eq!(extension("palsu.svg", b"halo").as_deref(), None);
        assert_eq!(extension("catatan.txt", b"halo"), None);
    }

    #[test]
    fn saves_next_to_note() {
        let root = temp_root("images-save");
        fs::create_dir_all(root.join("Kuliah")).unwrap();
        let note = root.join("Kuliah/Bab 1.md");
        fs::write(&note, "isi").unwrap();
        let note = note.to_string_lossy().into_owned();
        let first = save(&root, &note, "layar.png", PNG).unwrap();
        assert_eq!(first.link, "assets/layar.png");
        assert!(root.join("Kuliah/assets/layar.png").is_file());
        let same = save(&root, &note, "layar.png", PNG).unwrap();
        assert_eq!(same.link, "assets/layar.png");
        let other = save(&root, &note, "layar.png", b"\x89PNG\r\n\x1a\n1111").unwrap();
        assert_eq!(other.link, "assets/layar-2.png");
        assert!(save(&root, &note, "x.png", b"").is_err());
        assert!(save(&root, &note, "x.txt", b"halo").is_err());
        assert!(save(&root, &root.join("nope.md").to_string_lossy(), "x.png", PNG).is_err());

        let outside = temp_root("images-outside");
        fs::write(outside.join("foto.png"), PNG).unwrap();
        fs::write(outside.join("bukan.txt"), "x").unwrap();
        let result = import(
            &root,
            &note,
            &[
                outside.join("foto.png").to_string_lossy().into_owned(),
                outside.join("bukan.txt").to_string_lossy().into_owned(),
                outside.join("hilang.png").to_string_lossy().into_owned(),
            ],
        );
        assert_eq!(result.saved.len(), 1);
        assert_eq!(result.saved[0].link, "assets/foto.png");
        assert_eq!(
            result.skipped,
            vec!["bukan.txt".to_string(), "hilang.png".to_string()]
        );
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }
}
