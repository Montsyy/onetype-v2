# OneType

OneType adalah aplikasi untuk menulis dan mengelola catatan `.md` (Markdown) dan `.txt` di **Windows** dan **Android**. Semuanya berjalan **offline**: tanpa akun, tanpa internet, dan catatan tersimpan sebagai file biasa di folder pilihan Anda sendiri. Catatan bisa dikirim antar perangkat lewat Wi-Fi atau hotspot yang sama.

![Tampilan utama OneType di Windows](docs/screenshots/02-editor.png)

## Daftar isi

- [Unduh dan pasang](#unduh-dan-pasang)
- [Memulai: memilih folder penyimpanan](#memulai-memilih-folder-penyimpanan)
- [Mengelola catatan dan folder](#mengelola-catatan-dan-folder)
- [Menulis dan memformat](#menulis-dan-memformat)
- [Mencari dan mengganti teks](#mencari-dan-mengganti-teks)
- [Mengirim catatan ke perangkat lain](#mengirim-catatan-ke-perangkat-lain)
- [Menerima catatan](#menerima-catatan)
- [Auto-Import dari folder Download (Android)](#auto-import-dari-folder-download-android)
- [Tampilan dan pengaturan](#tampilan-dan-pengaturan)
- [Bahasa Indonesia dan English](#bahasa-indonesia-dan-english)
- [Pintasan keyboard](#pintasan-keyboard)
- [Pertanyaan umum dan pemecahan masalah](#pertanyaan-umum-dan-pemecahan-masalah)
- [Lisensi dan ketentuan](#lisensi-dan-ketentuan)

## Unduh dan pasang

Unduh versi terbaru dari halaman [Releases](https://github.com/Montsyy/onetype-v2/releases/latest).

| File | Untuk |
| --- | --- |
| `OneType_x.y.z_x64-setup.exe` | Windows 10/11, dengan installer |
| `OneType-x.y.z-portable.exe` | Windows 10/11, langsung jalan tanpa instalasi |
| `OneType-x.y.z-arm64.apk` | Android 7.0 ke atas |

**Windows**
1. Jalankan file `setup.exe`, lalu ikuti langkah instalasi. Versi portable cukup dijalankan langsung.
2. Jika muncul peringatan SmartScreen, pilih **More info**, lalu **Run anyway**.

**Android**
1. Unduh file `.apk` di HP, lalu buka.
2. Jika diminta, izinkan **Instal aplikasi tidak dikenal** untuk browser atau file manager yang Anda pakai.
3. Jika pemasangan gagal karena sudah ada versi lama dari sumber lain, hapus (uninstall) versi lama terlebih dahulu.

## Memulai: memilih folder penyimpanan

Saat pertama dibuka, OneType meminta folder tempat menyimpan catatan.

![Memilih folder penyimpanan](docs/screenshots/01-pilih-folder.png)

- **Pilih folder...** untuk memakai folder mana pun, misalnya folder yang disinkronkan dengan layanan cloud.
- **Gunakan folder default** untuk membuat folder `OneType` di dalam folder Documents.
- Di Android, aplikasi akan membuka layar **Akses semua file**. Aktifkan izin tersebut agar OneType bisa membaca dan menyimpan catatan di folder pilihan Anda.
- Tombol **Indonesia / English** di pojok kanan atas layar ini langsung mengganti bahasa aplikasi.
- Tautan **Syarat dan Ketentuan** di bagian bawah layar membuka ketentuan pemakaian OneType.

Untuk mengganti folder penyimpanan di kemudian hari, klik nama folder di bagian atas daftar file.

## Mengelola catatan dan folder

Daftar file menampilkan isi folder penyimpanan dalam bentuk pohon folder. Klik catatan untuk membukanya.

![Menu aksi pada file](docs/screenshots/03-menu-file.png)

- **File baru** membuat catatan `.md` atau `.txt`. Tombol ikon folder di sebelahnya membuat **folder baru**.
- Klik sebuah folder untuk membuka atau menutup isinya. Folder yang terakhir diklik menjadi lokasi awal untuk file dan folder baru.
- Jendela **File baru** dan **Folder baru** selalu menampilkan **Lokasi** tujuan. Tekan **Ubah** untuk memilih folder lain sebelum menekan **Buat**.
- File yang tidak berada di dalam folder mana pun dikumpulkan di grup **File tanpa folder**. Klik judul grup untuk menyembunyikan atau menampilkan isinya agar daftar tetap rapi. Klik ini juga menjadikan folder utama sebagai lokasi awal file baru. Pilihan sembunyikan atau tampilkan diingat saat aplikasi dibuka lagi, dan grup otomatis terbuka ketika Anda membuat file baru di folder utama.
- Tombol **⋯** pada file berisi **Ganti nama**, **Pindahkan**, **Kirim via LAN**, dan **Hapus**.
- Tombol **⋯** pada folder berisi **File baru di sini**, **Subfolder baru**, **Ganti nama**, **Pindahkan**, **Kirim isi folder**, dan **Hapus folder**.
- Kotak **Cari file...** mencari berdasarkan nama file atau nama folder.
- Tombol **Terbaru / Nama** mengubah urutan daftar.
- Tombol **Muat ulang** (ikon panah melingkar) menyegarkan daftar. Daftar juga diperbarui otomatis saat Anda kembali ke jendela OneType.

> Menghapus file atau folder bersifat permanen. OneType selalu meminta konfirmasi terlebih dahulu.

![Memilih lokasi file baru](docs/screenshots/15-file-baru.png)

<p>
  <img src="docs/screenshots/08-android-daftar.png" alt="Daftar file di Android" width="260">
</p>

## Menulis dan memformat

Catatan disimpan otomatis setiap kali Anda berhenti mengetik, jadi tidak ada tombol simpan yang perlu diingat. `Ctrl+S` tetap bisa dipakai untuk menyimpan saat itu juga.

- **Toolbar format:** judul, tebal, miring, coret, kode, tautan, daftar, daftar bernomor, checklist, kutipan, urungkan, ulangi, serta [cari dan ganti](#mencari-dan-mengganti-teks).
- **Mode tampilan** untuk file `.md`: **Edit**, **Berdampingan** (editor dan hasil di layar lebar), dan **Preview**. Di HP, gunakan tombol mata untuk beralih ke Preview.
- Menekan Enter di dalam daftar atau checklist otomatis melanjutkan butir berikutnya.
- Gambar dengan alamat relatif, misalnya `![](gambar/foto.png)`, ditampilkan dari folder penyimpanan. Tautan ke catatan lain di folder yang sama bisa diklik untuk membukanya.
- File `.txt` dibuka sebagai teks biasa tanpa format Markdown.

<p>
  <img src="docs/screenshots/09-android-editor.png" alt="Editor di Android" width="260">
  &nbsp;
  <img src="docs/screenshots/10-android-preview.png" alt="Preview di Android" width="260">
</p>

## Mencari dan mengganti teks

Tekan `Ctrl+F` atau ikon kaca pembesar di toolbar untuk mencari di dalam catatan yang sedang dibuka. Semua hasil langsung disorot, dan penghitung di samping kotak pencarian menunjukkan posisi hasil yang sedang dipilih, misalnya **2 dari 3**.

![Mencari dan mengganti teks](docs/screenshots/14-cari-ganti.png)

- `Enter` pindah ke hasil berikutnya, `Shift+Enter` ke hasil sebelumnya. Tombol panah atas dan bawah melakukan hal yang sama.
- **Aa** mencocokkan huruf besar dan kecil secara persis. Misalnya `Data` tidak akan cocok dengan `data`.
- **ab** hanya mencocokkan kata utuh. Misalnya `kata` tidak akan cocok dengan `katakan`.
- **`.*`** mengaktifkan ekspresi reguler (regex) untuk pencarian lanjutan. Pola yang tidak valid ditandai dengan pesan *Regex tidak valid*.
- Tekan `Ctrl+H` atau tombol panah di sisi kiri untuk menampilkan baris **Ganti**. **Ganti** mengganti hasil yang sedang dipilih, sedangkan **Ganti semua** mengganti seluruh hasil sekaligus. Penggantian bisa dibatalkan dengan `Ctrl+Z` di editor.
- Tekan `Esc` atau tombol **x** untuk menutup pencarian. Kata kunci dan pilihan pencarian tetap diingat saat berpindah catatan.

## Mengirim catatan ke perangkat lain

Pengirim dan penerima harus terhubung ke **Wi-Fi atau hotspot yang sama**. Internet tidak diperlukan.

1. Tekan **Kirim** di daftar file. Bisa juga lewat menu **⋯** pada file (**Kirim via LAN**) atau pada folder (**Kirim isi folder**).
2. Centang file yang ingin dikirim. Centang nama folder untuk memilih semua isinya.
3. Tekan **Buat kode**.
4. Tunjukkan **kode QR** atau **kode 6 digit** ke penerima, lalu biarkan jendela tetap terbuka sampai pengiriman selesai.

![Memilih file yang akan dikirim](docs/screenshots/04-kirim-pilih.png)

![Kode QR dan kode penerima](docs/screenshots/05-kirim-kode.png)

Kode hanya berlaku **10 menit** dan untuk **satu penerima**. Tekan **Buat kode baru** jika waktunya habis.

## Menerima catatan

1. Tekan **Terima** di daftar file.
2. Ketik **kode 6 digit** dari pengirim. Di Android, Anda juga bisa menekan **Pindai QR** lalu mengarahkan kamera ke QR di layar pengirim.
3. Catatan disimpan ke folder yang tertulis di **Simpan ke**. Tekan **Ubah** untuk memilih folder lain.

<p>
  <img src="docs/screenshots/11-android-terima.png" alt="Menerima dengan kode atau QR di Android" width="260">
  &nbsp;
  <img src="docs/screenshots/12-android-pindai.png" alt="Memindai QR di Android" width="260">
</p>

Setelah selesai, daftar file yang diterima ditampilkan dan bisa langsung dibuka. Struktur folder dari pengirim ikut terbawa. File dengan nama yang sudah ada tidak ditimpa, tetapi disimpan dengan nama baru, misalnya `catatan 2.md`.

![Catatan berhasil diterima](docs/screenshots/06-terima-selesai.png)

## Auto-Import dari folder Download (Android)

File `.md` yang Anda unduh dari browser, email, atau aplikasi chat biasanya masuk ke folder **Download**. OneType otomatis **memindahkan** file `.md` tersebut ke folder penyimpanan aktif saat aplikasi dibuka atau kembali ke layar, lalu menampilkan pemberitahuan seperti *"2 file .md baru diimpor"*.

- Tekan **Scan Download** di daftar file untuk memindai secara manual kapan saja.
- Jika nama file sudah ada, file baru diberi nomor, misalnya `catatan (1).md`. File lama tidak pernah ditimpa.
- Fitur ini bisa dimatikan lewat menu **Pengaturan** (ikon penggeser di pojok kanan atas), pada pilihan **Auto-Import Download**.

<p>
  <img src="docs/screenshots/13-android-pengaturan.png" alt="Pengaturan tampilan dan Auto-Import di Android" width="260">
</p>

## Tampilan dan pengaturan

Tekan ikon **Pengaturan** (ikon penggeser) di pojok kanan atas untuk membuka menu pengaturan:

- **Bahasa:** Indonesia atau English.
- **Tema:** Sistem, Terang, atau Gelap.
- **Ukuran huruf** editor dan preview.
- **Huruf editor:** Monospace atau Sans.
- **Nomor baris** di editor.
- **Animasi:** transisi dan efek gerak di seluruh aplikasi, misalnya saat membuka jendela, membuka folder, atau berganti tema. Matikan jika Anda lebih suka tampilan yang langsung berganti tanpa efek. Jika perangkat Anda diatur untuk mengurangi animasi, pilihan ini mati secara bawaan.
- **Auto-Import Download** (khusus Android).
- **Tentang & ketentuan:** versi aplikasi, Syarat dan Ketentuan, serta lisensi.

![Tema gelap dan pengaturan tampilan](docs/screenshots/07-tema-gelap.png)

## Bahasa Indonesia dan English

OneType tersedia dalam **Bahasa Indonesia** dan **English (US)**. Ganti bahasa lewat menu **Pengaturan**, bagian **Bahasa**, atau lewat tombol **Indonesia / English** di layar pemilihan folder. Seluruh tampilan, pesan, dan pemberitahuan langsung berganti tanpa perlu membuka ulang aplikasi, dan pilihan bahasa diingat untuk pembukaan berikutnya.

![OneType dalam bahasa Inggris](docs/screenshots/16-english.png)

## Pintasan keyboard

| Pintasan | Fungsi |
| --- | --- |
| `Ctrl+N` | File baru |
| `Ctrl+Shift+N` | Folder baru |
| `Ctrl+S` | Simpan sekarang |
| `Ctrl+E` | Beralih Edit / Preview |
| `Ctrl+B` / `Ctrl+I` | Tebal / miring |
| `Ctrl+K` | Sisipkan tautan |
| `Ctrl+F` | Cari di catatan |
| `Ctrl+H` | Cari dan ganti |
| `Enter` / `Shift+Enter` | Hasil pencarian berikutnya / sebelumnya |
| `Ctrl+Enter` (di kotak Ganti) | Ganti semua |
| `Esc` | Tutup pencarian atau jendela |
| `Ctrl+Z` / `Ctrl+Y` | Urungkan / ulangi |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Perbesar / perkecil / reset ukuran huruf |

## Pertanyaan umum dan pemecahan masalah

**Di mana catatan saya disimpan?**
Di folder penyimpanan yang Anda pilih, sebagai file `.md` dan `.txt` biasa. Anda bebas membukanya dengan aplikasi lain, menyalinnya, atau mencadangkannya. Jika file yang sedang terbuka diubah dari aplikasi lain, OneType memuat ulang isinya saat Anda kembali ke jendela OneType atau menekan **Muat ulang**.

**Apakah OneType butuh internet?**
Tidak. Semua fitur berjalan offline. Pengiriman catatan hanya memakai jaringan lokal (Wi-Fi atau hotspot) dan tidak melewati server mana pun.

**Penerima tidak menemukan pengirim.**
- Pastikan kedua perangkat terhubung ke Wi-Fi atau hotspot yang sama.
- Wi-Fi publik (kafe, kampus, kantor) sering memblokir komunikasi antar perangkat. Gunakan Wi-Fi rumah atau hotspot dari salah satu HP.
- Di Windows, izinkan OneType di Windows Firewall untuk jaringan **Private**, dan pastikan profil jaringan Wi-Fi Anda adalah **Private**, bukan **Public**.
- Coba pindai QR alih-alih mengetik kode, karena QR langsung berisi alamat pengirim.

**Kode dianggap salah atau kedaluwarsa.**
Kode hanya berlaku 10 menit dan untuk satu penerima. Tekan **Buat kode baru** di perangkat pengirim, lalu coba lagi.

**Kamera tidak terbuka saat memindai QR.**
Izinkan akses kamera saat diminta. Jika sebelumnya ditolak, tekan **Buka pengaturan izin aplikasi** pada pesan error, aktifkan izin **Kamera**, lalu coba lagi. Anda juga selalu bisa mengetik kode 6 digit secara manual.

**Catatan tidak muncul atau tidak bisa disimpan di Android.**
Pastikan izin **Akses semua file** untuk OneType sudah aktif di pengaturan Android, lalu tekan tombol **Muat ulang** di daftar file.

**Apakah pengiriman catatan aman?**
Kode berlaku singkat, hanya untuk satu penerima, dan pengiriman otomatis berhenti setelah beberapa kali kode salah. Data dikirim tanpa enkripsi di jaringan lokal, jadi gunakan fitur ini di jaringan yang Anda percaya, seperti Wi-Fi rumah atau hotspot sendiri.

**Batas ukuran pengiriman.**
Maksimal 100 file per pengiriman, 10 MB per file, dan 50 MB total. Hanya file `.md` dan `.txt` yang bisa dikirim.

## Lisensi dan ketentuan

OneType dirilis di bawah [Lisensi MIT](LICENSE). Pemakaian aplikasi diatur oleh [Syarat dan Ketentuan](TERMS.md) ([versi bahasa Inggris](TERMS.en.md)), yang menjelaskan data dan privasi, izin perangkat, pengiriman lewat jaringan lokal, Auto-Import Download, serta batasan tanggung jawab.

Kedua dokumen juga bisa dibaca langsung di aplikasi lewat **Pengaturan > Tentang & ketentuan**, beserta versi aplikasi dan daftar komponen sumber terbuka yang dipakai. Tautan pada ketentuan yang mengarah ke Lisensi MIT langsung membuka tab **Lisensi**, dan dokumen mengikuti bahasa aplikasi yang sedang dipakai.

![Tentang dan ketentuan](docs/screenshots/17-tentang.png)
