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
│  window.OneTypeAndroid (bridge Kotlin: SAF, izin, MulticastLock, cetak, Buka dengan, FGS)  │
└────────────────────────────────────────────┬──────────────────────────────────────────────┘
                                             │ invoke / event (IPC)
┌────────────────────────────────────────────┴──────────────────────────────────────────────┐
│ Rust core (src-tauri)                                                                      │
│  storage::   storage_activate (validasi + fs scope), storage_scan (pohon folder rekursif)  │
│  import::    import_md_from_downloads (Android: Download -> folder aktif, no-op di Windows)│
│  open::      take_pending_opens (argv & single-instance Windows, scope fs/asset per file)  │
│  search:: links:: images:: tags:: history:: trash:: backup::  fitur pustaka v2           │
│  peers::     perangkat tepercaya: SPAKE2, HMAC, server axum port 47232, sinkronisasi       │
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
5. File yang namanya sudah ada di folder tujuan dibandingkan dulu (lihat **Duplikat saat menerima**). Yang isinya berbeda ditahan di memori dan baru ditulis setelah pengguna memilih tindakan lewat `transfer_resolve`.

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
│   └── patch-android.mjs           injeksi izin, intent filter & service AndroidManifest, MainActivity, SyncService, proguard, ikon
├── src/                            frontend
│   ├── main.ts
│   ├── App.svelte                  layout, siklus hidup app, dialog, shortcut
│   ├── app.css
│   └── lib/
│       ├── platform.ts             deteksi Android + bridge Kotlin (OneTypeAndroid)
│       ├── errors.ts               normalisasi error Rust/plugin ke pesan ramah
│       ├── format.ts               waktu relatif & ukuran file (mengikuti bahasa aktif)
│       ├── motion.ts               transisi Svelte & View Transitions yang mengikuti pengaturan Animasi
│       ├── dismiss.ts              action use:dismiss: menutup dialog saat latar di luar panel diklik
│       ├── export.ts               cetak / simpan PDF (#ot-print + window.print / PrintManager) dan ekspor HTML
│       ├── openWith.ts             Buka dengan OneType: file dari argv Windows dan intent Android
│       ├── moveFlow.ts             alur pindah: coba langsung, bila bentrok buka tinjauan duplikat
│       ├── intakeFlow.ts           impor lewat pemilih file, file yang dijatuhkan, seret keluar, toast hasil
│       ├── i18n/
│       │   ├── i18n.svelte.ts      t(), plural {n:satu|banyak}, sinkron bahasa ke Rust (app_set_locale)
│       │   ├── id.ts               teks Bahasa Indonesia (sumber kunci)
│       │   └── en.ts               teks English (US), tipe dipaksa sama dengan id.ts
│       ├── api/
│       │   ├── storage.ts          storage_activate, folder picker desktop/Android, path default
│       │   ├── notes.ts            storage_scan, CRUD file & folder, validasi nama, simpan atomik
│       │   ├── transfer.ts         command transfer, event, payload QR, pemindai QR
│       │   ├── relocate.ts         move_check dan move_apply (pindah dengan cek duplikat)
│       │   ├── importer.ts         import_md_from_downloads
│       │   ├── open.ts             take_pending_opens + event onetype://open-files
│       │   ├── spell.ts            spell_check dan spell_suggest
│       │   └── intake.ts           intake_paths, intake_file (body mentah), drag_start
│       ├── qr/
│       │   └── decoder.ts          decode frame kamera: BarcodeDetector bila ada, jsQR sebagai cadangan
│       ├── editor/
│       │   ├── active.ts           registry editor dan kontainer preview yang sedang tampil
│       │   ├── outline.ts          daftar judul (parser lezer), lompat ke editor dan preview
│       │   ├── codemirror.ts       NoteEditor: CodeMirror 6, highlight Markdown, tema, nomor baris
│       │   ├── search.svelte.ts    panel pencarian kustom (SearchPanel.svelte) di sistem panel CodeMirror
│       │   ├── commands.ts         toolbar format (judul, tebal, daftar, checklist, tautan, dll)
│       │   ├── spell.ts            ViewPlugin ejaan: garis bergelombang, menu saran, kamus pribadi
│       │   └── preview.ts          marked + DOMPurify, highlight kode, gambar lokal, tautan, checklist aktif
│       ├── stores/
│       │   ├── settings.svelte.ts  plugin-store (settings.json)
│       │   ├── workspace.svelte.ts pohon folder, file aktif, auto-save, operasi folder
│       │   ├── importer.svelte.ts  auto-import Download (pemicu, throttle, toast)
│       │   ├── scanner.svelte.ts   sesi pemindaian QR (promise, validasi, tombol back via history)
│       │   ├── confirm.svelte.ts   dialog konfirmasi di dalam aplikasi
│       │   ├── moveReview.svelte.ts permintaan tinjauan duplikat saat memindahkan (promise)
│       │   ├── theme.svelte.ts     tema sistem/terang/gelap + warna status bar Android
│       │   ├── peers.svelte.ts     perangkat tepercaya, event, sinkronisasi otomatis berkala
│       │   └── toast.svelte.ts
│       └── components/             StorageSetup, Sidebar, NameDialog, MoveDialog, FolderPicker,
│                                   SendDialog, ReceiveDialog, ConflictReview, DiffView,
│                                   MoveReviewDialog, ScanOverlay, ConfirmDialog, NoteView,
│                                   EditorPane, PreviewPane, SearchPanel, SettingsMenu, AboutDialog,
│                                   NoteMenu, OutlineMenu, Segmented, Toggle, Toasts, Icon,
│                                   treeDrag.svelte.ts (seret dan tekan lama di sidebar)
└── src-tauri/                      backend Rust
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json
    ├── tauri.windows.conf.json     asosiasi file .md/.markdown + installer hooks (hanya build Windows)
    ├── tauri.linux.conf.json       target deb/rpm/AppImage + MimeType text/markdown dan text/plain (hanya build Linux)
    ├── windows/
    │   └── hooks.nsh               hook NSIS: OneType di "Open with" untuk .txt, refresh ikon Explorer
    ├── capabilities/
    │   └── default.json            core, dialog, store, fs (+ scope dasar)
    ├── dictionaries/               kamus Hunspell en_US (SCOWL) dan id_ID (LibreOffice, LGPL 3.0) beserta lisensinya
    ├── android/
    │   ├── MainActivity.kt         template yang disalin ke gen/android saat CI
    │   └── SyncService.kt          foreground service agar server perangkat tepercaya tetap terjangkau di latar belakang
    ├── icons/                      ikon desktop + android/mipmap-*
    └── src/
        ├── main.rs
        ├── lib.rs                  registrasi plugin, state, command
        ├── error.rs                AppError {kind, message} untuk frontend
        ├── i18n.rs                 bahasa pesan error (app_set_locale, pick, tr!)
        ├── storage.rs              storage_activate, storage_scan, StorageState
        ├── import.rs               import_md_from_downloads (Android) + no-op desktop
        ├── open.rs                 file dari argv/instance kedua, validasi, scope, take_pending_opens
        ├── relocate.rs             pindah file/folder dengan cek duplikat dan penggabungan folder
        ├── library.rs              helper bersama: root aktif, folder meta .onetype, tulis atomik, walk_files
        ├── search.rs               notes_search: cari isi semua catatan
        ├── links.rs                resolusi [[wikilink]] dan links_update saat ganti nama/pindah
        ├── images.rs               image_save / image_import ke <folder catatan>/assets
        ├── tags.rs                 tags_scan: #tag per catatan
        ├── history.rs              riwayat versi di .onetype/history
        ├── trash.rs                tempat sampah di .onetype/trash
        ├── backup.rs               backup_export / backup_import (ZIP)
        ├── spell.rs                spell_check / spell_suggest (crate spellbook, kamus disematkan)
        ├── intake.rs               intake_paths / intake_file (impor tanpa menimpa), drag_start (seret keluar)
        ├── peers/
        │   ├── mod.rs              command peers_*, PeerState, pairing, rencana dan penerapan sinkronisasi
        │   ├── auth.rs             HMAC-SHA256 untuk tanda tangan permintaan dan balasan
        │   ├── store.rs            peers.json: id perangkat ini dan daftar perangkat tepercaya
        │   ├── server.rs           server axum: hello, pair, inbox, sync/*
        │   ├── client.rs           permintaan bertanda tangan ke perangkat lain
        │   ├── discovery.rs        UDP 47233 + mDNS _onetype-peer._tcp
        │   ├── sync.rs             manifest, rencana tiga arah, operasi file terjaga hash
        │   └── tests.rs            uji loopback pairing dan sinkronisasi
        └── transfer/
            ├── mod.rs              command transfer_* dan TransferState
            ├── protocol.rs         tipe manifest, kode, sanitasi, batas
            ├── network.rs          daftar IP lokal, broadcast, filter peer LAN
            ├── discovery.rs        mDNS + UDP responder/browser
            ├── server.rs           server axum pengirim
            ├── client.rs           penerima: pencarian, unduh, cek duplikat, simpan anti-timpa
            ├── conflict.rs         normalisasi isi, diff baris dan kata (crate similar), pilihan
            └── tests.rs            uji loopback pengirim-penerima
```

`src-tauri/gen/` tidak di-commit: proyek Android dibuat ulang oleh CI lewat `tauri android init`, lalu dipatch oleh `scripts/patch-android.mjs`.

## Build via GitHub Actions

Workflow `.github/workflows/build.yml` berjalan saat push ke `main` atau manual lewat tab **Actions → Build OneType → Run workflow**.

| Job | Runner | Hasil (Artifact) |
|-----|--------|------------------|
| Windows | `windows-latest` | `OneType-windows`: installer NSIS `OneType_<versi>_x64-setup.exe` + `OneType-<versi>-portable.exe` |
| Linux | `ubuntu-22.04` | `OneType-linux`: `OneType-<versi>-amd64.deb`, `OneType-<versi>-x86_64.rpm`, `OneType-<versi>-x86_64.AppImage` |
| Android | `ubuntu-latest` | `OneType-android`: `OneType-<versi>-arm64.apk` (release, sudah ditandatangani) |

### Tanda tangan APK

Android menolak APK tanpa tanda tangan. Workflow memakai urutan berikut:

1. **Disarankan:** keystore milik sendiri dari GitHub Secrets.
2. **Fallback:** keystore CI yang dibuat otomatis lalu disimpan di cache Actions. Cache bisa hilang bila tidak dipakai 7 hari, dan cache Actions terpisah per branch, sehingga build dari branch lain bisa memakai keystore yang berbeda. APK dengan kunci berbeda tidak bisa menimpa versi yang terpasang ("konflik antar package"), jadi pengguna harus uninstall dulu.

Sertifikat rilis yang sah dicatat di `ANDROID_CERT_SHA256` (repository variable dengan nama sama, atau nilai bawaan di kedua workflow). Langkah **Sign APK** menulis SHA-256 sertifikat ke `signer-sha256.txt` di artifact `OneType-android` dan memberi peringatan bila tidak cocok. Workflow rilis menolak menerbitkan APK yang sertifikatnya tidak cocok. Bila kunci rilis sengaja diganti, perbarui nilai ini.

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

### Memindahkan keystore CI ke Secrets

Rilis 2.0.1 sampai 2.2.0 ditandatangani dengan keystore CI yang tersimpan di cache branch `claude/admiring-mccarthy-57mf8h` (sertifikat `98d90aa7…`). Agar build dari branch mana pun memakai kunci yang sama, pindahkan keystore itu ke Secrets sebelum cache-nya kedaluwarsa (7 hari tanpa dipakai). Workflow `.github/workflows/export-keystore.yml` mengekspornya dalam bentuk terenkripsi, karena artifact di repositori publik bisa diunduh siapa pun.

1. Buat passphrase acak di komputer sendiri, misalnya `openssl rand -base64 48`, lalu simpan sebagai secret `KEYSTORE_EXPORT_PASSPHRASE`.
2. Jalankan **Actions → Export Android keystore → Run workflow** dengan branch `claude/admiring-mccarthy-57mf8h`. Workflow memeriksa bahwa sertifikat keystore sama dengan `ANDROID_CERT_SHA256`, mengenkripsinya dengan AES-256 (PBKDF2, 600.000 iterasi), lalu mengunggah artifact `onetype-keystore-encrypted` yang otomatis dihapus setelah 1 hari.
3. Unduh artifact itu, ekstrak zip-nya, lalu dekripsi dan ubah ke base64:

   ```bash
   openssl enc -d -aes-256-cbc -pbkdf2 -iter 600000 \
     -in onetype-release-keystore.jks.enc -out onetype.jks
   keytool -list -v -keystore onetype.jks -storepass onetype-ci | grep SHA256
   base64 -w0 onetype.jks > onetype.jks.b64
   ```

   `openssl` meminta passphrase dari langkah 1. Baris `SHA256` harus diawali `98:D9:0A:A7`.
4. Tambahkan secret `ANDROID_KEYSTORE_BASE64` (isi `onetype.jks.b64`), `ANDROID_KEYSTORE_PASSWORD` = `onetype-ci`, `ANDROID_KEY_ALIAS` = `onetype`, dan `ANDROID_KEY_PASSWORD` = `onetype-ci`.
5. Hapus artifact `onetype-keystore-encrypted` dari halaman run, hapus secret `KEYSTORE_EXPORT_PASSPHRASE`, dan simpan `onetype.jks` di tempat aman di luar repositori. Kehilangan file ini berarti pengguna harus uninstall sebelum bisa memasang versi berikutnya.
6. Jalankan **Build OneType** di `main` dan pastikan langkah **Sign APK** tidak lagi memberi peringatan sertifikat.

## Rilis

Workflow `.github/workflows/release.yml` (**Actions → Release OneType → Run workflow**) menerbitkan GitHub Release dari artifact sebuah run **Build OneType** yang sukses, lengkap dengan `SHA256SUMS.txt`.

1. Naikkan versi yang sama di `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, dan `src-tauri/tauri.conf.json`. Tag rilis wajib sama dengan versi di `tauri.conf.json`, misalnya `v1.0.0`.
2. Tulis catatan rilis di `.github/release-notes/v<versi>.md`. Bila file ini tidak ada, catatan dibuat otomatis dari daftar commit.
3. Jalankan **Build OneType** untuk commit tersebut dan tunggu sampai sukses.
4. Jalankan **Release OneType** dengan `mode` **publish**, `run_id` dari run build tadi, dan `tag` sesuai versi.
5. Untuk menambah file Linux ke rilis yang sudah terbit, jalankan **Release OneType** dengan `mode` **add-linux**, `run_id` dari build yang punya artifact `OneType-linux`, dan `tag` rilis tersebut. File `.deb`, `.rpm`, dan `.AppImage` diunggah, `SHA256SUMS.txt` diperbarui, dan catatan rilis diganti dengan isi `.github/release-notes/<tag>.md` bila ada.

Untuk memperbarui catatan rilis yang sudah terbit, ubah file `.github/release-notes/v<versi>.md`, lalu jalankan **Release OneType** dari branch yang berisi perubahan itu dengan `mode` **update-notes** dan `tag` rilisnya. `run_id` tidak diperlukan. Hanya deskripsi rilis yang berubah, sedangkan judul, status pre-release, dan file unduhan tetap.

## Editor

| Fitur | `.md` | `.txt` |
|-------|-------|--------|
| Highlight sintaks (termasuk blok kode berbahasa) | Ya | Teks biasa |
| Mode Edit / Berdampingan (layar lebar) / Preview | Ya | Edit saja |
| Toolbar format + Enter melanjutkan daftar | Ya | Undo, redo, cari |
| Cari & ganti, undo per file, auto-save | Ya | Ya |
| Centang checklist di Preview | Ya | Tidak |
| Daftar isi (outline) | Ya | Tidak |
| Cetak / simpan PDF, ekspor HTML | Ya | Ya (teks biasa) |

Pintasan: `Ctrl+S` simpan, `Ctrl+N` file baru, `Ctrl+Shift+N` folder baru, `Ctrl+E` Edit/Preview, `Ctrl+P` cetak atau simpan PDF, `Ctrl+B` tebal, `Ctrl+I` miring, `Ctrl+K` tautan, `Ctrl+F` cari, `Ctrl+=`/`Ctrl+-`/`Ctrl+0` ukuran huruf.

Preview bersifat offline: gambar relatif (mis. `![](gambar/foto.png)`) dimuat dari folder penyimpanan lewat asset protocol (untuk file eksternal, dari folder file itu sendiri), gambar dan tautan internet tidak dibuka, tautan ke `.md`/`.txt` lain di folder yang sama membuka file tersebut.

- **Checklist di Preview:** renderer `marked` menandai checkbox task dengan `data-task`, lalu `enableTasks` mencocokkannya dengan posisi `TaskMarker` dari parser lezer (jumlah dan status harus sama, bila tidak semua checkbox tetap nonaktif). Klik mengganti satu karakter di dokumen lewat `view.dispatch` dengan `userEvent: "input.toggle"`, sehingga menjadi satu langkah undo tersendiri dan tersimpan oleh auto-save. Checkbox HTML mentah dan isi blok kode tidak pernah diubah.
- **Daftar isi:** `outlineOf()` memakai parser lezer (`ATXHeading1-6`, `SetextHeading1-2`) sehingga judul di dalam blok kode diabaikan. Teks judul dibersihkan dari markup. Lompatan di editor memakai `EditorView.scrollIntoView`, di preview mencocokkan urutan atau teks heading. Lompatan jauh di preview langsung didekatkan dulu baru digulir halus agar tidak lambat. Tombol daftar isi tampil di header pada layar lebar, sedangkan di layar sempit lewat menu ⋯.
- **Cetak dan PDF:** catatan dirender ulang ke `#ot-print` di `body`, gambar ditunggu selesai dimuat, lalu `window.print()` (desktop) atau `OneTypeAndroid.printPage()` yang memakai `PrintManager` + `WebView.createPrintDocumentAdapter` (Android). CSS `@media print` menyembunyikan seluruh aplikasi dan memakai tema terang. Gambar internet tidak dimuat, sama seperti preview.
- **Ekspor HTML:** dialog simpan dari `plugin-dialog` (di Android berupa `ACTION_CREATE_DOCUMENT`, hasilnya URI `content://` yang ditulis lewat `plugin-fs`). File berisi CSS mandiri (terang dan gelap), gambar lokal disematkan sebagai data URI, gambar internet dibiarkan sebagai tautan.

## Folder dan pengelompokan

- Sidebar menampilkan pohon folder dari folder penyimpanan aktif (hingga 8 tingkat). Folder yang dibuka dan ditutup diingat di `settings.json`.
- Tombol folder di samping **File baru** membuat folder baru. Menu ⋯ pada folder: **File baru di sini**, **Subfolder baru**, **Ganti nama**, **Pindahkan**, **Kirim isi folder**, **Hapus folder** (beserta isinya, dengan konfirmasi).
- Menu ⋯ pada file: **Ganti nama**, **Pindahkan** ke folder lain, **Kirim via LAN**, **Hapus**.
- Mengklik folder menjadikannya lokasi untuk file/folder baru (ditandai di bawah tombol). Folder file yang sedang dibuka otomatis menjadi lokasi aktif.
- Mengganti nama atau memindahkan folder yang berisi file aktif tetap aman: perubahan disimpan dulu dan editor mengikuti path baru.
- Folder tersembunyi (diawali titik) dan folder yang hanya berisi file non-catatan tidak ditampilkan. Folder kosong tetap tampil.
- **Seret untuk memindahkan** (`treeDrag.svelte.ts`): di desktop, seret dengan mouse setelah bergeser 5 px. Di Android, tekan lama 420 ms (getar singkat lewat `OneTypeAndroid.haptic()`), lalu geser. Gerakan cepat sebelum waktu tekan lama tetap menggulir daftar, dan ketukan biasa tetap membuka file. Target dicari dengan `elementFromPoint` + atribut `data-drop`, folder tertutup terbuka otomatis setelah 700 ms, daftar menggulir sendiri di dekat tepi, `Esc` membatalkan. Area **Lepas di sini untuk memindahkan ke luar folder** muncul di atas daftar. Pemindahan memakai `moveFlow.moveItem` yang sama dengan dialog **Pindahkan**.

### Duplikat saat memindahkan

`moveFlow.moveItem` mencoba `workspace.moveNote` / `moveFolder` lebih dulu. Hanya bila hasilnya `UserError` jenis `exists` (tujuan sudah punya nama yang sama), alur beralih ke `workspace.mergeMove`:

1. `move_check(source, target_dir)` (`relocate.rs`) memvalidasi dengan `canonicalize`: sumber dan tujuan harus di dalam folder penyimpanan, sumber bukan folder akar, dan folder tidak boleh dipindah ke dalam dirinya sendiri. Lalu pohon sumber ditelusuri, dan setiap catatan yang path tujuannya sudah ada dicatat sebagai `MoveConflict` (ukuran, waktu ubah, `identical`, dan diff dari `transfer::conflict::compare`).
2. Bila ada bentrok, `moveReview.ask` membuka `MoveReviewDialog` (memakai `ConflictReview` mode `move`). Item yang isinya sama sudah terpilih **Hapus salinan ini**. **Batal** atau `Esc` mengembalikan `null` dan tidak ada yang berubah.
3. `move_apply(source, target_dir, choices)` menjalankan pemindahan per entri:
   - Tujuan belum ada: `rename` langsung (folder utuh sekaligus).
   - Folder tujuan sudah ada: digabung rekursif, folder sumber dihapus bila sudah kosong.
   - Catatan bentrok: `replace` menimpa lewat `rename` (bila isinya sama, sumber cukup dihapus dan tujuan tidak disentuh), `keepBoth` memakai nama `nama 2.md`, `skip` membiarkan file di tempat asal (`MoveOutcome.left`).
   - File non-catatan yang bentrok: dihapus dari sumber bila byte-nya identik, selain itu dibiarkan.
4. `workspace.#afterMove` memetakan path aktif lewat `MoveOutcome.moved`, menyegarkan pohon, dan memuat ulang catatan aktif bila isinya diganti (`replaced`). Toast menyebut jumlah file yang tertinggal bila ada.

## Transfer LAN

**Kirim:** tombol **Kirim** di sidebar, menu file **Kirim via LAN**, atau menu folder **Kirim isi folder**. Pilih file (bisa per folder), tekan **Buat kode**, lalu tunjukkan QR atau kode 6 digit ke penerima.

**Terima:** tombol **Terima**, pilih folder tujuan (opsional), lalu ketik kode atau tekan **Pindai QR** (Android). Pilihan **Susunan folder** (`settings.receiveKeepFolders`, bawaan `false`): **Langsung ke folder ini** menyimpan semua file tepat di folder tujuan tanpa subfolder pengirim (`keep_folders = false` di `transfer_receive`, `folder` setiap file dikosongkan), sedangkan **Ikuti folder pengirim** membuat subfolder pengirim di dalam folder tujuan. Bila dua file masuk dalam satu sesi berakhir di path yang sama, file kedua disimpan sebagai `nama 2.md` (`Collected.written`), bukan dianggap bentrok. File yang namanya sudah ada tidak pernah langsung ditimpa (lihat bagian berikut).

### Duplikat saat menerima

Untuk setiap file masuk, `client::store` mengecek apakah file dengan nama hasil sanitasi sudah ada di folder tujuan.

- **Isi sama:** dibandingkan setelah normalisasi (BOM UTF-8 dibuang, `\r\n` jadi `\n`). File dilewati dan dilaporkan di `ReceiveResult.identical`, jadi tidak muncul `nama 2.md` yang isinya kembar.
- **Isi berbeda:** file tidak ditulis. `conflict::compare` membuat diff baris (algoritma Patience, batas waktu 500 ms) dengan 3 baris konteks dan penanda kata yang berubah (`iter_inline_changes`). Payload dibatasi 400 baris dan 400 karakter per baris (`truncated`). Data masuk disimpan di `TransferState.pending`, lalu dikirim ke UI sebagai `ReceiveResult.conflicts`.
- **Pilihan pengguna** (`ConflictReview.svelte` + `DiffView.svelte`): **Pakai versi baru** (`replace`, ditulis atomik lewat file `.onetype-tmp` lalu rename), **Simpan keduanya** (`keepBoth`, lewat `save_unique` jadi `nama 2.md`), atau **Pertahankan punyaku** (`skip`). Tombol **Untuk semua file** mengisi semua pilihan sekaligus, dan **Lanjutkan** aktif setelah setiap file punya pilihan.
- Menutup dialog sebelum **Lanjutkan** memanggil `transfer_discard_pending`: versi masuk dibuang, file lokal tidak berubah, dan muncul pemberitahuan. Pending juga dikosongkan setiap kali penerimaan baru dimulai.
- Sebelum menerima dan sebelum menerapkan pilihan, editor menyimpan perubahan yang tertunda (`workspace.flush`). Setelah itu `workspace.refresh` memuat ulang catatan yang sedang terbuka bila isinya diganti.

Keamanan dan batas:
- Kode berlaku 10 menit, hanya untuk satu penerima (dikunci ke IP penerima pertama), dan sesi berhenti otomatis setelah 10 percobaan kode salah.
- Hanya file `.md`/`.txt` dari folder penyimpanan aktif yang bisa dikirim. Maksimal 100 file, 10 MB per file, 50 MB per sesi.
- Nama file dan folder dari pengirim disanitasi (tanpa `..`, path absolut, karakter terlarang, nama cadangan Windows). Ekstensi selain `.md`/`.txt` diubah menjadi `.txt`.
- Hanya alamat jaringan lokal (privat, link-local, CGNAT, atau satu subnet) yang dihubungi. Lalu lintas berupa HTTP biasa tanpa enkripsi, jadi gunakan di jaringan tepercaya (Wi-Fi rumah atau hotspot sendiri).

Jika penerima tidak menemukan pengirim: pastikan kedua perangkat di Wi-Fi/hotspot yang sama, Wi-Fi tidak mengaktifkan *client/AP isolation* (umum di Wi-Fi publik), dan di Windows OneType diizinkan di firewall untuk jaringan **Private**. Memindai QR biasanya tetap berhasil walau mDNS/broadcast diblokir.

## Fitur pustaka v2

Semua data tambahan disimpan di folder tersembunyi `<root>/.onetype/`. `walk_files` dan `storage_scan` melewati nama yang diawali titik, jadi folder ini tidak tampil, tidak dicari, tidak ikut cadangan, dan tidak ikut sinkronisasi.

- **Pencarian isi** (`search.rs`): membaca semua `.md`/`.txt`, mengembalikan baris yang cocok beserta kolom karakter. Frontend mengubah kolom karakter ke offset UTF-16 sebelum memindahkan kursor.
- **Tautan `[[...]]`** (`links.rs`, `src/lib/links.ts`): urutan resolusi adalah folder yang sama, lalu `.md`, lalu jalur terdangkal, lalu abjad. Saat ganti nama atau pindah, `links_update` menulis ulang tautan di luar blok kode.
- **Gambar** (`images.rs`): disimpan di `<folder catatan>/assets/` dengan nama unik `nama-N.ext`, file identik dipakai ulang, batas 25 MB. Body gambar dikirim mentah lewat IPC dengan header `x-note` dan `x-name`.
- **Tag dan favorit** (`tags.rs`): tag diambil di luar kode dan judul, huruf kecil, tag angka saja diabaikan. Favorit disimpan sebagai jalur absolut di `settings.favorites` dan ikut berpindah saat ganti nama.
- **Riwayat versi** (`history.rs`): satu versi paling sering tiap 10 menit, disimpan 30 hari, maksimal 50 versi, minimal 5 tetap disimpan, snapshot maksimal 5 MB.
- **Tempat sampah** (`trash.rs`): item dipindah ke `.onetype/trash/<id>/` beserta metadata, dihapus permanen setelah 30 hari.
- **Cadangan ZIP** (`backup.rs`): manifest `onetype-backup.json`, total maksimal 1 GB. Impor tidak pernah menimpa: file identik dilewati, file berbeda disimpan sebagai `nama N.ext`, entri tidak aman dilewati.
- **Tag di tautan**: `#` yang didahului `](` (misalnya `[teks](#judul)`) bukan tag. Aturan ini ada di `tags.rs` dan `src/lib/tags.ts`, jadi keduanya harus diubah bersama.

## Impor dan seret file

Semua jalur masuk memakai `backup::place`, jadi tidak pernah menimpa: isi identik dilewati, isi berbeda disimpan sebagai `nama N.ext`. Hanya `.md` dan `.txt` yang diterima. Teks dibaca sebagai UTF-8 atau UTF-16 (BOM dibuang), file yang berisi byte NUL ditolak. Batasnya 10 MB per catatan (gambar dalam folder 25 MB), 2000 file, dan 500 MB per impor.

- **Desktop:** tombol **Impor file** memakai dialog `open` (filter md/txt) lalu `intake_paths(paths, folder)`. File yang dijatuhkan ke jendela datang dari `getCurrentWebview().onDragDropEvent` di `App.svelte`. Gambar diserahkan ke editor seperti sebelumnya, jalur lain dikirim ke `intake_paths`. Folder diimpor rekursif (catatan dan gambar saja, nama berawalan titik dilewati), dan folder di dalam root atau yang memuat root ditolak. Folder tujuan diambil dari elemen `[data-drop]` di bawah kursor.
- **Android:** bridge `pickNotes()` membuka `OpenMultipleDocuments`. File yang dijatuhkan dari aplikasi lain ditangkap `setOnDragListener` di WebView, izin dibuka dengan `requestDragAndDropPermissions`. Keduanya mengisi antrean yang diambil JS lewat `takeIncomingFiles()` (maksimal 100 file), lalu setiap file dikirim ke `intake_file` sebagai body mentah dengan header `x-folder` dan `x-name`.
- **Seret keluar:** saat catatan diseret di sidebar dan kursor mencapai 4 px dari tepi jendela, seret internal dibatalkan dan `drag_start` dipanggil. File selalu disalin dulu ke `temp/onetype-drag/<ms>/` (dibersihkan setelah 1 jam), jadi yang dijatuhkan adalah salinan. Windows memakai `SHCreateItemFromParsingName`, `BindToHandler(BHID_DataObject)`, dan `SHDoDragDrop` dengan `DROPEFFECT_COPY` di thread utama. Linux memakai `drag_begin_with_coordinates` GTK dengan target `text/uri-list`. Android memakai `startDragAndDrop` dengan URI `FileProvider` (`$packageName.fileprovider`, path cache). Plugin `tauri-plugin-drag` tidak dipakai karena bergantung pada gtk 0.18, sedangkan Tauri memakai gtk 0.19.

## Pemeriksa ejaan

- Kamus Hunspell disematkan dengan `include_str!` dan dimuat sekali per bahasa (`OnceLock`) oleh crate `spellbook`. `en_US` berasal dari paket npm `dictionary-en` 4.0.0 (SCOWL, MIT dan gaya BSD). `id_ID` berasal dari proyek kamus LibreOffice (LGPL 3.0, teks LGPL dan GPL ada di folder `dictionaries`).
- Sebuah kata dianggap benar bila benar di salah satu bahasa yang dipilih. Apostrof melengkung dinormalisasi, akhiran `'s` dicoba, dan kata berhubung benar bila setiap bagiannya benar. `spell_check` menerima maksimal 4000 kata per panggilan, `spell_suggest` mengembalikan maksimal 6 saran gabungan.
- Frontend hanya memeriksa rentang yang terlihat, dengan cache per kombinasi bahasa. Kode, URL, HTML, wikilink, tag, email, kata camelCase atau huruf besar semua, dan kata yang menempel pada angka, `_`, `@`, `/`, atau `\` dilewati. Kata di posisi kursor tidak ditandai. Kamus pribadi disimpan di `settings.spellWords`. Pemeriksa ejaan mati secara bawaan (`settings.spellCheck` hanya aktif bila bernilai `true`).

**Tanpa internet.** Aplikasi tidak melakukan permintaan ke internet sama sekali: CSP `connect-src` hanya `'self' ipc: http://ipc.localhost`, dan pemeriksaan versi baru dari 2.1.0 sudah dihapus di 2.1.1. Jangan menambahkan fitur yang butuh internet.

## Perangkat tepercaya dan sinkronisasi

**Identitas.** `app_data_dir/peers.json` menyimpan `id` acak 128 bit milik perangkat ini dan daftar perangkat tepercaya (`id`, nama, rahasia 32 byte dalam hex, sakelar `sync`, waktu ditambahkan/terlihat/sinkron, alamat terakhir).

**Pairing.** Tuan rumah memanggil `peers_pair_host`: kode 6 digit berlaku 3 menit dan maksimal 5 percobaan. Server axum dinyalakan di TCP 47232 (port acak bila terpakai) dan menjawab kueri UDP 47233 serta mDNS `_onetype-peer._tcp.local.`. Perangkat yang bergabung mencari tuan rumah yang sedang pairing lalu menjalankan SPAKE2 (Ed25519, identitas `id` kedua pihak):

1. `POST /v2/pair/start {id, name, msg, port}`. Tuan rumah membalas `{id, name, msg, confirm}` dengan `confirm = HMAC(K, "confirm-b", idA, idB)`.
2. Penggabung memeriksa `confirm`, lalu `POST /v2/pair/finish {id, confirm}` dengan label `confirm-a`.
3. Keduanya menyimpan `secret = HMAC(K, "onetype-pair-secret", idA, idB)`. Kode tidak pernah dikirim lewat jaringan, dan tebakan salah hanya bisa dicoba secara online.

**Tanda tangan.** Setiap permintaan membawa `x-ot-device`, `x-ot-time`, `x-ot-nonce`, dan `x-ot-sig = HMAC(secret, "onetype-req-v1", method, path+query, time, nonce, sha256(body))`. Server menolak selisih waktu lebih dari 5 menit dan nonce yang sudah dipakai. Balasan ditandatangani dengan `HMAC(secret, "onetype-res-v1", nonce, status, sha256(body))` dan diperiksa klien. Data tidak dienkripsi, hanya diautentikasi.

**Endpoint.** `GET /v2/hello` dan `/v2/pair/*` tanpa tanda tangan. Bertanda tangan: `POST /v2/inbox?name=` (simpan ke root, isi sama dilewati, nama bentrok dibuat unik), `GET /v2/sync/manifest`, `GET|PUT /v2/sync/file?rel=&expect=`, `POST /v2/sync/delete?rel=&expect=`, `POST /v2/sync/commit`, `POST /v2/unpair`. Rute sinkronisasi membalas 403 bila sakelar sinkronisasi untuk perangkat itu mati dan 412 bila folder penyimpanan belum dipilih. `PUT` dan `delete` membalas 409 bila hash file saat ini tidak sama dengan `expect` (`none` berarti file belum ada).

**Sinkronisasi.** `peers_sync_plan` mengambil manifest kedua sisi (jalur relatif, ukuran, waktu, sha256; maksimal 25 MB per file dan 20.000 file) dan membandingkannya dengan base terakhir di `.onetype/sync/<id perangkat>.json`:

| Lokal | Jauh | Hasil |
| --- | --- | --- |
| sama dengan jauh | | tidak ada perubahan |
| sama dengan base | berubah | tarik |
| berubah | sama dengan base | kirim |
| keduanya berubah | | konflik, kecuali isinya sama setelah normalisasi baris (dikirim) |
| sama dengan base | terhapus | hapus lokal (ke tempat sampah) |
| terhapus | sama dengan base | hapus di perangkat lain |
| berubah | terhapus, atau sebaliknya | dipertahankan dan disalin ke sisi yang kosong |

Hanya jalur yang lolos `sync::syncable` (`.md`, `.txt`, dan gambar yang didukung) yang masuk manifest, rencana, dan `target()` di server, jadi file lain di folder penyimpanan tidak pernah ikut tersinkron atau diterima.

`peers_sync_apply` menerapkan rencana dengan memeriksa hash di setiap langkah, menyimpan riwayat versi sebelum menimpa catatan, lalu menyimpan base baru di kedua sisi lewat `/v2/sync/commit`. Pilihan konflik: `replace` memakai versi perangkat lain, `keepBoth` menyimpan versi perangkat lain sebagai `nama (Perangkat).ext` di kedua sisi, `skip` memakai versi perangkat ini di kedua sisi. Langkah yang gagal mempertahankan entri base lama sehingga dicoba lagi pada sinkronisasi berikutnya.

**Event.** `peers:inbox` (file masuk), `peers:changed` (perangkat lain mengubah file, frontend memuat ulang pustaka), `peers:paired` (perangkat dipasangkan dari sisi lain), `peers:unpaired` (perangkat lain melepas perangkat ini).

**Sinkronisasi otomatis.** `settings.autoSyncMinutes` berupa bilangan bulat menit: 0 berarti mati, selain itu 1 sampai 1440 (`clampAutoSync`). Dialog Perangkat tepercaya menampilkan preset 5, 15, 30, dan 60 menit serta **Kustom** dengan satuan menit atau jam. Store `peers` memeriksa setiap 15 detik. Bila waktunya tiba, perangkat dipindai, lalu untuk setiap perangkat yang terjangkau dan sakelar sinkronisasinya aktif dibuat rencana. Rencana tanpa konflik langsung diterapkan. Rencana dengan konflik dibuang (`peers_sync_discard`) dan toast **Tinjau** membuka dialog Perangkat tepercaya dengan tinjauan biasa. Sinkronisasi otomatis tidak berjalan selama dialog itu terbuka (`peers.manual`).

## Auto-Import Download (Android)

- Command Rust `import_md_from_downloads` memindai `/storage/emulated/0/Download` (tidak rekursif) dan **memindahkan** semua file `.md` ke folder penyimpanan aktif. Di Windows command ini no-op (mengembalikan daftar kosong).
- Pemindahan memakai `std::fs::rename`, dengan fallback `std::fs::copy` + `std::fs::remove_file` bila beda mount point. Jika sumber gagal dihapus, salinan dibatalkan agar tidak terjadi duplikasi.
- Nama yang sudah ada tidak ditimpa: `catatan.md` menjadi `catatan (1).md`, `catatan (2).md`, dan seterusnya.
- File tersembunyi (mis. `.pending-...` milik DownloadManager) dan file yang diubah kurang dari 3 detik lalu (masih diunduh) dilewati sampai pemindaian berikutnya.
- Pemicu otomatis: saat aplikasi dibuka, saat kembali ke foreground (`visibilitychange` dan event resume dari `MainActivity`), dan setelah folder penyimpanan diganti. Pemicu manual: tombol **Scan Download sekarang** di menu pengaturan, di bawah toggle Auto-Import Download (hanya Android).
- Toggle **Auto-Import Download** ada di menu pengaturan (ikon slider di kanan atas), disimpan di `tauri-plugin-store` (`autoImportDownloads`, default aktif). Tombol manual tetap berfungsi walau toggle mati.
- Izin: `MANAGE_EXTERNAL_STORAGE` (Android 11+), `WRITE_EXTERNAL_STORAGE` sampai API 29, dan `READ_EXTERNAL_STORAGE` sampai API 32 sudah diinjeksi oleh `scripts/patch-android.mjs`. Bila izin "Akses semua file" belum diberikan, tombol manual membuka layar pengaturannya. Command ini memakai `std::fs` di Rust sehingga tidak membutuhkan scope `plugin-fs`, dan command aplikasi Tauri v2 otomatis diizinkan untuk jendela `main` karena proyek tidak memakai app manifest ACL.

## Buka dengan OneType

**Windows**
- `tauri.windows.conf.json` mendaftarkan `.md` dan `.markdown` (ProgID `OneType.Markdown`) lewat macro `APP_ASSOCIATE` bawaan template NSIS Tauri. Nilai default lama disimpan dan dikembalikan saat uninstall.
- `windows/hooks.nsh` (`NSIS_HOOK_POSTINSTALL` / `NSIS_HOOK_POSTUNINSTALL`) menambahkan ProgID `OneType.Text` ke `OpenWithProgids` milik `.txt` (juga `.md` dan `.markdown`) tanpa mengubah aplikasi default `.txt`, lalu memanggil `SHChangeNotify` agar ikon Explorer diperbarui. Semua kunci ditulis ke `HKCU` (mode `currentUser`).
- `tauri-plugin-single-instance` (hanya desktop, didaftarkan paling awal) meneruskan argumen instance kedua ke instance yang sedang berjalan, lalu jendela utama dimunculkan dan difokuskan.
- `open.rs` menerima argumen dari `std::env::args_os()` saat start dan dari callback single-instance: path relatif digabung dengan working directory, harus file biasa berekstensi `.md`, `.markdown`, atau `.txt`, maksimal 10 MB. Scope `plugin-fs` hanya dibuka untuk file itu dan file sementara `.onetype-tmp`, scope asset untuk foldernya (agar gambar relatif tampil). Daftar disimpan di `OpenState` lalu diambil frontend lewat `take_pending_opens` (setelah folder penyimpanan siap) dan event `onetype://open-files`.
- Frontend: file di dalam folder penyimpanan dibuka sebagai catatan biasa (perbandingan path tanpa beda huruf besar kecil). File di luar folder dibuka sebagai catatan eksternal (`NoteEntry.external`): label **Eksternal** di header, disimpan di tempat, tidak masuk daftar sidebar, tidak menjadi `lastOpenedFile`, dan saat jendela kembali fokus dicek dengan `stat` (dimuat ulang bila berubah, ditutup bila hilang).

**Android**
- `patch-android.mjs` menambahkan tiga intent filter ke `MainActivity` (blok bertanda `onetype-open-with`, aman dijalankan berulang): `VIEW`/`EDIT` untuk `text/markdown`, `text/x-markdown`, `text/plain` (skema `content` dan `file`), `VIEW`/`EDIT` dengan `*/*` + `pathPattern` `.md`/`.MD`/`.markdown` untuk file manager yang mengirim MIME `application/octet-stream`, serta `SEND`/`SEND_MULTIPLE` untuk menu Bagikan.
- `MainActivity` menangani intent di `onCreate` (hanya bila `savedInstanceState == null` dan bukan dari daftar Recent) dan `onNewIntent` (`launchMode="singleTask"`). Isi dibaca di thread terpisah lewat `ContentResolver` (maks. 10 MB, maks. 20 file, BOM UTF-8/UTF-16 ditangani, file berisi byte NUL ditolak sebagai biner), lalu diantrekan dan diberitahukan lewat event `onetype:open-request`. JS mengambil antrean dengan `OneTypeAndroid.takeOpenRequests()`.
- Path asli dicoba dibaca (skema `file`, dokumen `externalstorage`, `raw:` dari Downloads, atau kolom `_data`) hanya untuk mengenali file yang sudah ada di folder penyimpanan, yang langsung dibuka tanpa disalin.
- File lain disalin ke akar folder penyimpanan dengan nama yang disanitasi (`workspace.importText`): bila nama yang sama sudah ada dengan isi identik, catatan itu yang dibuka, bila berbeda dibuat `nama 2.md`. Teks dari menu Bagikan (`EXTRA_TEXT`) menjadi catatan `.md` bernama subjek atau baris pertamanya.

## Catatan platform

**Android**
- Akses folder bebas memakai izin `MANAGE_EXTERNAL_STORAGE` (cocok untuk sideload/pribadi). Aplikasi akan membuka layar pengaturan "Akses semua file" saat pertama memilih folder.
- Folder dipilih lewat Storage Access Framework, lalu URI dikonversi menjadi path biasa (mis. `/storage/emulated/0/Documents/Catatan`).
- `MulticastLock` diaktifkan selama dialog Kirim/Terima terbuka agar mDNS/UDP broadcast bisa diterima.
- `SyncService` adalah foreground service bertipe `connectedDevice` (izin `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_CONNECTED_DEVICE`, `POST_NOTIFICATIONS`, `WAKE_LOCK`, `CHANGE_WIFI_STATE`, diinjeksi `patch-android.mjs` bersama elemen `<service>` bertanda `onetype-sync-service`). Selama berjalan, proses tidak dibekukan sistem sehingga server axum perangkat tepercaya tetap menjawab, dan service memegang `WifiLock` serta `MulticastLock`. JS menyalakannya lewat bridge `setBackgroundService(enabled, title, text)` bila `settings.backgroundSync` aktif dan ada perangkat dengan sinkronisasi menyala. Status disimpan di SharedPreferences `onetype-service` dan dipulihkan di `onResume`. `stopWithTask` membuat service berhenti saat aplikasi dihapus dari daftar terbaru, dan `onDestroy` Activity yang `isFinishing` juga menghentikannya. Izin notifikasi Android 13+ diminta sekali.
- Saat catatan yang terbuka dimuat ulang dari disk (sinkronisasi, pembaruan tautan, pindah), `workspace.docReload` bernilai `disk` atau `restore` dan `EditorPane` memakai `NoteEditor.replace` (transaksi selisih minimal, `Transaction.remote`) alih-alih `setState`. Bila editor sedang fokus, bridge `restartInput()` memanggil `InputMethodManager.restartInput` agar keyboard Android membaca ulang teks.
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
