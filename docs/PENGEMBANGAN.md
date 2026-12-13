# OneType: Catatan Pengembangan

Dokumen ini berisi detail teknis untuk pengembang: arsitektur, struktur folder, build, dan perilaku internal. Panduan penggunaan aplikasi (dalam bahasa Inggris) ada di [README](../README.md).

Editor dan pengelola file `.md` / `.txt` yang 100% offline untuk **Windows** dan **Android**, dibangun dengan **Tauri v2** (Rust) + **Svelte 5** + **TypeScript** + **Tailwind CSS v4** + **CodeMirror 6**. Transfer file antar perangkat dilakukan lewat jaringan lokal (Wi-Fi/Hotspot) tanpa internet.

## Arsitektur

```
┌──────────────────────────── WebView (Svelte 5 + TS + Tailwind) ────────────────────────────┐
│  Sidebar (pohon folder)   EditorPane (CodeMirror 6)   PreviewPane (marked + DOMPurify)     │
│  SendDialog (QR + kode)   ReceiveDialog (kode / pindai QR)   MoveDialog / FolderPicker      │
│        │                         │                                  │                       │
│  stores/*.svelte.ts ── plugin-store (settings.json: folder, tema, folder terbuka, auto-import)
│        │                         │                                  │                       │
│  plugin-dialog (folder picker desktop)   plugin-fs (CRUD file/folder)   getUserMedia + jsQR │
│  window.OneTypeAndroid (bridge Kotlin: SAF, izin, MulticastLock, nama perangkat)          │
└────────────────────────────────────────────┬──────────────────────────────────────────────┘
                                             │ invoke / event (IPC)
┌────────────────────────────────────────────┴──────────────────────────────────────────────┐
│ Rust core (src-tauri)                                                                      │
│  storage::   storage_activate (validasi + fs scope), storage_scan (pohon folder rekursif)  │
│  import::    import_md_from_downloads (Android: Download -> folder aktif, no-op di Windows)│
│  transfer::  protocol.rs   kode 6 digit, sanitasi nama file/folder, batas ukuran           │
│              network.rs    if-addrs + local-ip-address, skor antarmuka Wi-Fi/LAN          │
│              server.rs     axum + tokio, HTTP sementara di 0.0.0.0:<port acak>             │
│              discovery.rs  mdns-sd (_onetype._tcp) + UDP broadcast port 47231             │
│              client.rs     reqwest (tanpa TLS/proxy), unduh ke folder tujuan               │
└────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Alur transfer LAN

1. Pengirim memilih file lalu menekan **Buat kode**. Rust membaca file (hanya dari folder aktif), membuat kode 6 digit, menyalakan server axum di port acak, mengiklankan `_onetype._tcp.local.` lewat mDNS, dan menjawab UDP broadcast di port 47231.
2. UI pengirim menampilkan QR berisi `{"v":1,"ip","port","token","ips":[...]}` beserta kode pendek dan hitung mundur 10 menit.
3. Penerima memindai QR (Android, kamera WebView lewat `getUserMedia` dan decoder `jsQR`) **atau** mengetik kode. Dengan QR, penerima langsung menghubungi IP yang tertera. Dengan kode, penerima mencari pengirim lewat mDNS dan UDP broadcast secara paralel lalu mencoba kode ke setiap kandidat.
4. Penerima mengambil `GET /v1/manifest` dan `GET /v1/files/{id}` dengan header `x-onetype-token`, menyimpan file ke folder tujuan (struktur subfolder ikut dibuat), lalu `POST /v1/done`. Server pengirim langsung mati.

## Struktur folder

```
onetype-v2/
├── .github/
│   ├── workflows/build.yml         CI: build .exe (Windows) dan .apk (Android)
│   ├── workflows/release.yml       rilis GitHub dari artifact sebuah run build
│   └── release-notes/v<versi>.md   catatan rilis per tag
├── LICENSE                         Lisensi MIT
├── TERMS.md / TERMS.en.md          Syarat dan Ketentuan (Indonesia / English), juga tampil di aplikasi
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
│   ├── App.svelte                  layout, siklus hidup app, dialog, shortcut
│   ├── app.css
│   └── lib/
│       ├── platform.ts             deteksi Android + bridge Kotlin (OneTypeAndroid)
│       ├── errors.ts               normalisasi error Rust/plugin ke pesan ramah
│       ├── format.ts               waktu relatif & ukuran file (mengikuti bahasa aktif)
│       ├── motion.ts               transisi Svelte & View Transitions yang mengikuti pengaturan Animasi
│       ├── i18n/
│       │   ├── i18n.svelte.ts      t(), plural {n:satu|banyak}, sinkron bahasa ke Rust (app_set_locale)
│       │   ├── id.ts               teks Bahasa Indonesia (sumber kunci)
│       │   └── en.ts               teks English (US), tipe dipaksa sama dengan id.ts
│       ├── api/
│       │   ├── storage.ts          storage_activate, folder picker desktop/Android, path default
│       │   ├── notes.ts            storage_scan, CRUD file & folder, validasi nama, simpan atomik
│       │   ├── transfer.ts         command transfer, event, payload QR, pemindai QR
│       │   └── importer.ts         import_md_from_downloads
│       ├── qr/
│       │   └── decoder.ts          decode frame kamera: BarcodeDetector bila ada, jsQR sebagai cadangan
│       ├── editor/
│       │   ├── codemirror.ts       NoteEditor: CodeMirror 6, highlight Markdown, tema, nomor baris
│       │   ├── search.svelte.ts    panel pencarian kustom (SearchPanel.svelte) di sistem panel CodeMirror
│       │   ├── commands.ts         toolbar format (judul, tebal, daftar, checklist, tautan, dll)
│       │   └── preview.ts          marked + DOMPurify, highlight kode, gambar lokal, tautan, dokumen statis
│       ├── stores/
│       │   ├── settings.svelte.ts  plugin-store (settings.json)
│       │   ├── workspace.svelte.ts pohon folder, file aktif, auto-save, operasi folder
│       │   ├── importer.svelte.ts  auto-import Download (pemicu, throttle, toast)
│       │   ├── scanner.svelte.ts   sesi pemindaian QR (promise, validasi, tombol back via history)
│       │   ├── confirm.svelte.ts   dialog konfirmasi di dalam aplikasi
│       │   ├── theme.svelte.ts     tema sistem/terang/gelap + warna status bar Android
│       │   └── toast.svelte.ts
│       └── components/             StorageSetup, Sidebar, NameDialog, MoveDialog, FolderPicker,
│                                   SendDialog, ReceiveDialog, ScanOverlay, ConfirmDialog, NoteView,
│                                   EditorPane, PreviewPane, SearchPanel, SettingsMenu, AboutDialog,
│                                   Segmented, Toggle, Toasts, Icon
└── src-tauri/                      backend Rust
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json
    ├── capabilities/
    │   └── default.json            core, dialog, store, fs (+ scope dasar)
    ├── android/
    │   └── MainActivity.kt         template yang disalin ke gen/android saat CI
    ├── icons/                      ikon desktop + android/mipmap-*
    └── src/
        ├── main.rs
        ├── lib.rs                  registrasi plugin, state, command
        ├── error.rs                AppError {kind, message} untuk frontend
        ├── i18n.rs                 bahasa pesan error (app_set_locale, pick, tr!)
        ├── storage.rs              storage_activate, storage_scan, StorageState
        ├── import.rs               import_md_from_downloads (Android) + no-op desktop
        └── transfer/
            ├── mod.rs              command transfer_* dan TransferState
            ├── protocol.rs         tipe manifest, kode, sanitasi, batas
            ├── network.rs          daftar IP lokal, broadcast, filter peer LAN
            ├── discovery.rs        mDNS + UDP responder/browser
            ├── server.rs           server axum pengirim
            ├── client.rs           penerima: pencarian, unduh, simpan anti-timpa
            └── tests.rs            uji loopback pengirim-penerima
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

## Rilis

Workflow `.github/workflows/release.yml` (**Actions → Release OneType → Run workflow**) menerbitkan GitHub Release dari artifact sebuah run **Build OneType** yang sukses, lengkap dengan `SHA256SUMS.txt`.

1. Naikkan versi yang sama di `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, dan `src-tauri/tauri.conf.json`. Tag rilis wajib sama dengan versi di `tauri.conf.json`, misalnya `v0.2.0`.
2. Tulis catatan rilis di `.github/release-notes/v<versi>.md`. Bila file ini tidak ada, catatan dibuat otomatis dari daftar commit.
3. Jalankan **Build OneType** untuk commit tersebut dan tunggu sampai sukses.
4. Jalankan **Release OneType** dengan `mode` **publish**, `run_id` dari run build tadi, dan `tag` sesuai versi.

Untuk memperbarui catatan rilis yang sudah terbit, ubah file `.github/release-notes/v<versi>.md`, lalu jalankan **Release OneType** dari branch yang berisi perubahan itu dengan `mode` **update-notes** dan `tag` rilisnya. `run_id` tidak diperlukan. Hanya deskripsi rilis yang berubah, sedangkan judul, status pre-release, dan file unduhan tetap.

## Editor

| Fitur | `.md` | `.txt` |
|-------|-------|--------|
| Highlight sintaks (termasuk blok kode berbahasa) | Ya | Teks biasa |
| Mode Edit / Berdampingan (layar lebar) / Preview | Ya | Edit saja |
| Toolbar format + Enter melanjutkan daftar | Ya | Undo, redo, cari |
| Cari & ganti, undo per file, auto-save | Ya | Ya |

Pintasan: `Ctrl+S` simpan, `Ctrl+N` file baru, `Ctrl+Shift+N` folder baru, `Ctrl+E` Edit/Preview, `Ctrl+B` tebal, `Ctrl+I` miring, `Ctrl+K` tautan, `Ctrl+F` cari, `Ctrl+=`/`Ctrl+-`/`Ctrl+0` ukuran huruf.

Preview bersifat offline: gambar relatif (mis. `![](gambar/foto.png)`) dimuat dari folder penyimpanan lewat asset protocol, gambar dan tautan internet tidak dibuka, tautan ke `.md`/`.txt` lain di folder yang sama membuka file tersebut.

## Folder dan pengelompokan

- Sidebar menampilkan pohon folder dari folder penyimpanan aktif (hingga 8 tingkat). Folder yang dibuka dan ditutup diingat di `settings.json`.
- Tombol folder di samping **File baru** membuat folder baru. Menu ⋯ pada folder: **File baru di sini**, **Subfolder baru**, **Ganti nama**, **Pindahkan**, **Kirim isi folder**, **Hapus folder** (beserta isinya, dengan konfirmasi).
- Menu ⋯ pada file: **Ganti nama**, **Pindahkan** ke folder lain, **Kirim via LAN**, **Hapus**.
- Mengklik folder menjadikannya lokasi untuk file/folder baru (ditandai di bawah tombol). Folder file yang sedang dibuka otomatis menjadi lokasi aktif.
- Mengganti nama atau memindahkan folder yang berisi file aktif tetap aman: perubahan disimpan dulu dan editor mengikuti path baru.
- Folder tersembunyi (diawali titik) dan folder yang hanya berisi file non-catatan tidak ditampilkan. Folder kosong tetap tampil.

## Transfer LAN

**Kirim:** tombol **Kirim** di sidebar, menu file **Kirim via LAN**, atau menu folder **Kirim isi folder**. Pilih file (bisa per folder), tekan **Buat kode**, lalu tunjukkan QR atau kode 6 digit ke penerima.

**Terima:** tombol **Terima**, pilih folder tujuan (opsional), lalu ketik kode atau tekan **Pindai QR** (Android). File yang namanya sudah ada tidak ditimpa, melainkan disimpan sebagai `nama 2.md`. Struktur subfolder dari pengirim ikut dibuat di dalam folder tujuan.

Keamanan dan batas:
- Kode berlaku 10 menit, hanya untuk satu penerima (dikunci ke IP penerima pertama), dan sesi berhenti otomatis setelah 10 percobaan kode salah.
- Hanya file `.md`/`.txt` dari folder penyimpanan aktif yang bisa dikirim. Maksimal 100 file, 10 MB per file, 50 MB per sesi.
- Nama file dan folder dari pengirim disanitasi (tanpa `..`, path absolut, karakter terlarang, nama cadangan Windows). Ekstensi selain `.md`/`.txt` diubah menjadi `.txt`.
- Hanya alamat jaringan lokal (privat, link-local, CGNAT, atau satu subnet) yang dihubungi. Lalu lintas berupa HTTP biasa tanpa enkripsi, jadi gunakan di jaringan tepercaya (Wi-Fi rumah atau hotspot sendiri).

Jika penerima tidak menemukan pengirim: pastikan kedua perangkat di Wi-Fi/hotspot yang sama, Wi-Fi tidak mengaktifkan *client/AP isolation* (umum di Wi-Fi publik), dan di Windows OneType diizinkan di firewall untuk jaringan **Private**. Memindai QR biasanya tetap berhasil walau mDNS/broadcast diblokir.

## Auto-Import Download (Android)

- Command Rust `import_md_from_downloads` memindai `/storage/emulated/0/Download` (tidak rekursif) dan **memindahkan** semua file `.md` ke folder penyimpanan aktif. Di Windows command ini no-op (mengembalikan daftar kosong).
- Pemindahan memakai `std::fs::rename`, dengan fallback `std::fs::copy` + `std::fs::remove_file` bila beda mount point. Jika sumber gagal dihapus, salinan dibatalkan agar tidak terjadi duplikasi.
- Nama yang sudah ada tidak ditimpa: `catatan.md` menjadi `catatan (1).md`, `catatan (2).md`, dan seterusnya.
- File tersembunyi (mis. `.pending-...` milik DownloadManager) dan file yang diubah kurang dari 3 detik lalu (masih diunduh) dilewati sampai pemindaian berikutnya.
- Pemicu otomatis: saat aplikasi dibuka, saat kembali ke foreground (`visibilitychange` dan event resume dari `MainActivity`), dan setelah folder penyimpanan diganti. Pemicu manual: tombol **Scan Download sekarang** di menu pengaturan, di bawah toggle Auto-Import Download (hanya Android).
- Toggle **Auto-Import Download** ada di menu pengaturan (ikon slider di kanan atas), disimpan di `tauri-plugin-store` (`autoImportDownloads`, default aktif). Tombol manual tetap berfungsi walau toggle mati.
- Izin: `MANAGE_EXTERNAL_STORAGE` (Android 11+), `WRITE_EXTERNAL_STORAGE` sampai API 29, dan `READ_EXTERNAL_STORAGE` sampai API 32 sudah diinjeksi oleh `scripts/patch-android.mjs`. Bila izin "Akses semua file" belum diberikan, tombol manual membuka layar pengaturannya. Command ini memakai `std::fs` di Rust sehingga tidak membutuhkan scope `plugin-fs`, dan command aplikasi Tauri v2 otomatis diizinkan untuk jendela `main` karena proyek tidak memakai app manifest ACL.

## Catatan platform

**Android**
- Akses folder bebas memakai izin `MANAGE_EXTERNAL_STORAGE` (cocok untuk sideload/pribadi). Aplikasi akan membuka layar pengaturan "Akses semua file" saat pertama memilih folder.
- Folder dipilih lewat Storage Access Framework, lalu URI dikonversi menjadi path biasa (mis. `/storage/emulated/0/Documents/Catatan`).
- `MulticastLock` diaktifkan selama dialog Kirim/Terima terbuka agar mDNS/UDP broadcast bisa diterima.
- Pemindai QR berjalan di dalam WebView (`getUserMedia` + `jsQR`), bukan plugin native, sehingga tetap berfungsi walau Activity dibuat ulang oleh sistem. Izin kamera diminta saat pertama memindai. Tombol kembali (back) membatalkan pemindaian. QR selain kode OneType diabaikan dan pemindaian berlanjut.
- Konfirmasi hapus memakai dialog di dalam aplikasi, bukan dialog native, dengan alasan yang sama.
- `scripts/patch-android.mjs` menambahkan `configChanges` (density, fontScale, colorMode, dan lainnya) agar Activity tidak dibuat ulang saat pengaturan tampilan sistem berubah.

**Windows**
- Saat pertama kali mengirim file, Windows Defender Firewall akan meminta izin. Pilih **Private networks**. Profil jaringan Wi-Fi juga harus *Private*, bukan *Public*.
- Membutuhkan WebView2 Runtime (sudah bawaan Windows 10 21H2+ dan Windows 11).

## Pengembangan lokal (opsional)

```bash
npm install
npm run tauri dev
npm run tauri android dev
```

Uji backend (termasuk transfer loopback pengirim-penerima dan auto-import):

```bash
cd src-tauri && cargo test --lib
```
