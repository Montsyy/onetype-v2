# OneType

Editor dan pengelola file `.md` / `.txt` yang 100% offline untuk **Windows** dan **Android**, dibangun dengan **Tauri v2** (Rust) + **Svelte 5** + **TypeScript** + **Tailwind CSS v4** + **CodeMirror 6**. Transfer file antar perangkat dilakukan lewat jaringan lokal (Wi-Fi/Hotspot) tanpa internet.

## Arsitektur

```
┌──────────────────────────── WebView (Svelte 5 + TS + Tailwind) ────────────────────────────┐
│  Sidebar / FileList     EditorPane (CodeMirror 6)     PreviewPane (marked + DOMPurify)     │
│  SendDialog (QR)        ReceiveDialog (scan QR / kode)                                     │
│        │                         │                                  │                       │
│  stores/*.svelte.ts ── plugin-store (settings.json: storageDir, tema, mode editor)          │
│        │                         │                                  │                       │
│  plugin-dialog (folder picker desktop)   plugin-fs (CRUD file)   plugin-barcode-scanner     │
│  window.OneTypeAndroid (bridge Kotlin: folder picker SAF, izin All Files, MulticastLock)    │
└────────────────────────────────────────────┬──────────────────────────────────────────────┘
                                             │ invoke / event (IPC)
┌────────────────────────────────────────────┴──────────────────────────────────────────────┐
│ Rust core (src-tauri)                                                                      │
│  storage::  validasi path, daftar folder aktif ke fs scope, nama file aman, auto-save      │
│  transfer:: token.rs   kode one-time 6 digit + kedaluwarsa                                 │
│             server.rs  axum + tokio, HTTP sementara di 0.0.0.0:<port acak>                 │
│             discovery  mdns-sd (_onetype._tcp) + fallback UDP broadcast                    │
│             client.rs  reqwest (tanpa TLS) unduh file ke folder aktif                      │
│             local-ip-address  IP LAN untuk payload QR {"ip","port","token"}                │
└────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Alur transfer LAN

1. Pengirim menekan **Kirim** → Rust membuat kode 6 digit, menyalakan server axum, mengiklankan mDNS dan mendengarkan UDP broadcast.
2. UI pengirim menampilkan QR berisi `{"ip","port","token"}` dan kode pendek.
3. Penerima memindai QR (Android, `tauri-plugin-barcode-scanner`) **atau** mengetik kode → Rust mencari pengirim via mDNS/UDP.
4. Penerima mengunduh file dengan token, menyimpannya ke folder penyimpanan aktif, lalu token hangus dan server dimatikan.

## Struktur folder

```
onetype-v2/
├── .github/workflows/build.yml     CI: build .exe (Windows) dan .apk (Android)
├── app-icon.png                    sumber ikon (npx tauri icon app-icon.png)
├── index.html
├── package.json
├── vite.config.ts
├── svelte.config.js
├── tsconfig.json
├── scripts/
│   └── patch-android.mjs           injeksi izin AndroidManifest, MainActivity, proguard, ikon
├── src/                            frontend
│   ├── main.ts
│   ├── App.svelte                  layout, siklus hidup app, shortcut Ctrl+S / Ctrl+N
│   ├── app.css
│   └── lib/
│       ├── platform.ts             deteksi Android + bridge Kotlin (OneTypeAndroid)
│       ├── errors.ts               normalisasi error Rust/plugin ke pesan ramah
│       ├── format.ts               waktu relatif & ukuran file
│       ├── api/
│       │   ├── storage.ts          storage_activate, folder picker desktop/Android, path default
│       │   └── notes.ts            CRUD file via plugin-fs, validasi nama, simpan atomik
│       ├── editor/
│       │   ├── codemirror.ts       NoteEditor: CodeMirror 6, highlight Markdown, tema, nomor baris
│       │   ├── commands.ts         toolbar format (judul, tebal, daftar, checklist, tautan, dll)
│       │   └── preview.ts          marked + DOMPurify, highlight kode, gambar lokal, tautan
│       ├── stores/
│       │   ├── settings.svelte.ts  plugin-store (settings.json): folder, mode tampilan, tema, huruf
│       │   ├── workspace.svelte.ts daftar file, file aktif, auto-save
│       │   ├── theme.svelte.ts     tema sistem/terang/gelap + warna status bar Android
│       │   └── toast.svelte.ts
│       └── components/             StorageSetup, Sidebar, NameDialog, NoteView, EditorPane,
│                                   PreviewPane, AppearanceMenu, Toasts, Icon
└── src-tauri/                      backend Rust
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json
    ├── capabilities/
    │   ├── default.json            core, dialog, store, fs (+ scope dasar)
    │   └── mobile.json             barcode-scanner (android, iOS)
    ├── android/
    │   └── MainActivity.kt         template yang disalin ke gen/android saat CI
    ├── icons/                      ikon desktop + android/mipmap-*
    └── src/
        ├── main.rs
        ├── lib.rs                  registrasi plugin + command
        ├── error.rs                AppError {kind, message} untuk frontend
        ├── storage.rs              storage_activate: buat/validasi folder, uji tulis, fs & asset scope
        └── transfer/               (modul 3)
```

`src-tauri/gen/` tidak di-commit: proyek Android dibuat ulang oleh CI lewat `tauri android init`, lalu dipatch oleh `scripts/patch-android.mjs`.

## Build via GitHub Actions

Workflow `.github/workflows/build.yml` berjalan saat push ke `main` atau manual lewat tab **Actions → Build OneType → Run workflow**.

| Job | Runner | Hasil (Artifact) |
|-----|--------|------------------|
| Windows | `windows-latest` | `OneType-windows`: installer NSIS `OneType_<versi>_x64-setup.exe` + `OneType-<versi>-portable.exe` |
| Android | `ubuntu-latest` | `OneType-android`: `OneType-<versi>-arm64.apk` (release, sudah ditandatangani) |

### Tanda tangan APK

Android menolak APK tanpa tanda tangan. Workflow memakai urutan berikut:

1. **Disarankan:** keystore milik sendiri dari GitHub Secrets.
2. **Fallback:** keystore CI yang dibuat otomatis lalu disimpan di cache Actions. Cache bisa hilang bila tidak dipakai 7 hari; bila itu terjadi, uninstall versi lama sebelum memasang APK baru.

Membuat keystore sendiri (sekali saja, di perangkat mana pun yang punya JDK):

```bash
keytool -genkeypair -v -keystore onetype.jks -storetype PKCS12 -alias onetype \
  -keyalg RSA -keysize 2048 -validity 10000
base64 -w0 onetype.jks
```

Lalu tambahkan di **Settings → Secrets and variables → Actions**:

| Secret | Isi |
|--------|-----|
| `ANDROID_KEYSTORE_BASE64` | output `base64` di atas |
| `ANDROID_KEYSTORE_PASSWORD` | password keystore |
| `ANDROID_KEY_ALIAS` | `onetype` |
| `ANDROID_KEY_PASSWORD` | password key (boleh sama) |

## Editor

| Fitur | `.md` | `.txt` |
|-------|-------|--------|
| Highlight sintaks (termasuk blok kode berbahasa) | Ya | Teks biasa |
| Mode Edit / Berdampingan (layar lebar) / Preview | Ya | Edit saja |
| Toolbar format + Enter melanjutkan daftar | Ya | Undo, redo, cari |
| Cari & ganti, undo per file, auto-save | Ya | Ya |

Pintasan: `Ctrl+S` simpan, `Ctrl+N` file baru, `Ctrl+E` Edit/Preview, `Ctrl+B` tebal, `Ctrl+I` miring, `Ctrl+K` tautan, `Ctrl+F` cari, `Ctrl+=`/`Ctrl+-`/`Ctrl+0` ukuran huruf.

Preview bersifat offline: gambar relatif (mis. `![](gambar/foto.png)`) dimuat dari folder penyimpanan lewat asset protocol, gambar dan tautan internet tidak dibuka, tautan ke `.md`/`.txt` lain di folder yang sama membuka file tersebut.

## Catatan platform

**Android**
- Akses folder bebas memakai izin `MANAGE_EXTERNAL_STORAGE` (cocok untuk sideload/pribadi). Aplikasi akan membuka layar pengaturan "Akses semua file" saat pertama memilih folder.
- Folder dipilih lewat Storage Access Framework, lalu URI dikonversi menjadi path biasa (mis. `/storage/emulated/0/Documents/Catatan`).
- `MulticastLock` diaktifkan selama pencarian perangkat agar mDNS/UDP broadcast bisa diterima.
- Izin kamera diminta saat memindai QR.

**Windows**
- Saat pertama kali mengirim file, Windows Defender Firewall akan meminta izin. Pilih **Private networks**.
- Membutuhkan WebView2 Runtime (sudah bawaan Windows 10 21H2+ dan Windows 11).

## Pengembangan lokal (opsional)

```bash
npm install
npm run tauri dev
npm run tauri android dev
```
