# Syarat dan Ketentuan OneType

Terakhir diperbarui: 17 Desember 2026

Syarat dan Ketentuan ini mengatur pemakaian aplikasi OneType ("Aplikasi") untuk Windows, Linux, dan Android. Dengan memasang atau memakai Aplikasi, Anda menyetujui ketentuan berikut. Jika tidak setuju, mohon untuk tidak memasang atau memakai Aplikasi.

## 1. Tentang Aplikasi

OneType adalah editor catatan `.md` (Markdown) dan `.txt` yang bekerja sepenuhnya offline, dilengkapi pengelola file dan transfer file melalui jaringan lokal. Aplikasi dikembangkan oleh Montsyy ("Pengembang") dan disediakan secara gratis.

## 2. Lisensi

Kode sumber OneType dirilis di bawah [Lisensi MIT](LICENSE). Hak Anda untuk memakai, menyalin, mengubah, dan mendistribusikan perangkat lunak ini diatur oleh lisensi tersebut. Jika ada perbedaan antara dokumen ini dan Lisensi MIT mengenai hak-hak itu, Lisensi MIT yang berlaku.

Aplikasi juga memuat komponen sumber terbuka dari pihak ketiga, antara lain Tauri, Svelte, CodeMirror, marked, DOMPurify, qrcode, jsQR, dan spellbook, serta kamus pemeriksa ejaan: kamus bahasa Inggris dari SCOWL (lisensi MIT dan gaya BSD) dan kamus bahasa Indonesia dari proyek kamus LibreOffice (GNU LGPL 3.0). Setiap komponen tetap tunduk pada lisensinya masing-masing.

## 3. Data dan privasi

- OneType tidak memerlukan akun dan tidak mengumpulkan, mengirim, atau menjual data Anda. Aplikasi tidak memuat iklan, analitik, maupun telemetri.
- Catatan disimpan sebagai file biasa di folder penyimpanan yang Anda pilih, dan pengaturan Aplikasi disimpan di perangkat Anda sendiri. Seluruh catatan yang Anda buat tetap menjadi milik Anda.
- Aplikasi tidak memerlukan internet. Gambar dari internet tidak dimuat dan tautan eksternal tidak dibuka. Jaringan lokal hanya dipakai untuk Kirim, Terima, perangkat tepercaya, dan sinkronisasi (lihat bagian 5).
- Aplikasi tidak pernah terhubung ke internet, termasuk untuk memeriksa versi baru.
- Pemeriksa ejaan berjalan sepenuhnya di perangkat Anda. Kata-kata di catatan dan kamus pribadi Anda tidak pernah dikirim ke mana pun.

## 4. Izin perangkat

Aplikasi hanya meminta izin yang dibutuhkan fiturnya:

- **Akses semua file (Android):** untuk membaca dan menyimpan catatan di folder pilihan Anda serta untuk Auto-Import Download.
- **Kamera (Android):** hanya aktif saat Anda membuka Pindai QR. Gambar kamera diproses langsung di perangkat dan tidak disimpan maupun dikirim ke mana pun.
- **Jaringan lokal:** untuk menemukan perangkat lain dan mentransfer file melalui Wi-Fi atau hotspot yang sama. Di Windows, sistem dapat meminta izin Firewall saat pertama kali Anda mengirim file.
- **Getar (Android):** untuk umpan balik singkat saat QR berhasil dipindai.
- **Notifikasi dan layanan latar depan (Android):** bila **Tetap aktif di latar belakang** menyala, Aplikasi menjalankan layanan yang menjaga perangkat tetap bisa dijangkau perangkat tepercaya di jaringan lokal dan menampilkan notifikasi selama layanan itu berjalan. Layanan ini tidak terhubung ke internet. Anda dapat mematikannya di **Perangkat tepercaya**.

## 5. Kirim dan Terima melalui jaringan lokal

- File dikirim langsung antarperangkat di jaringan lokal yang sama, tanpa melewati server atau internet.
- Setiap pengiriman memakai kode 6 digit yang berlaku selama 10 menit dan hanya dapat dipakai oleh satu perangkat penerima. Siapa pun di jaringan yang sama yang mengetahui kode atau memindai QR dapat menjadi penerima, jadi bagikan kode hanya kepada orang yang Anda tuju.
- Data dikirim tanpa enkripsi. Gunakan fitur ini hanya di jaringan yang Anda percayai dan hindari mengirim informasi sensitif melalui Wi-Fi publik.

## 6. Auto-Import Download (Android)

Jika diaktifkan, OneType secara otomatis memindahkan file `.md` dari folder Download ke folder penyimpanan Anda. File dipindahkan, bukan disalin, sehingga tidak lagi berada di folder Download. Fitur ini dapat dimatikan kapan saja melalui Pengaturan.

## 7. Tanggung jawab pengguna

- Anda bertanggung jawab atas isi catatan dan file yang Anda buat, simpan, atau kirim menggunakan Aplikasi.
- Menghapus file atau folder di OneType menghapusnya secara permanen dan tidak dapat dibatalkan.
- Jika Anda memilih Penyimpanan internal aplikasi di Android, catatan ikut terhapus saat Aplikasi di-uninstall.
- Buat cadangan data penting secara berkala, terutama sebelum mengganti folder penyimpanan, meng-uninstall Aplikasi, atau berganti perangkat.
- Gunakan Aplikasi sesuai hukum yang berlaku dan jangan memakainya untuk menyimpan atau menyebarkan konten yang melanggar hak orang lain.

## 8. Tanpa jaminan

Aplikasi disediakan "sebagaimana adanya" (as is) dan "sebagaimana tersedia" (as available), tanpa jaminan apa pun, baik tersurat maupun tersirat, termasuk namun tidak terbatas pada jaminan kelayakan untuk diperdagangkan, kesesuaian untuk tujuan tertentu, dan ketiadaan pelanggaran. Pengembang tidak menjamin Aplikasi bebas dari kesalahan, berjalan tanpa gangguan, atau cocok untuk setiap perangkat.

## 9. Batasan tanggung jawab

Sejauh diizinkan oleh hukum yang berlaku, Pengembang tidak bertanggung jawab atas kerugian atau kerusakan apa pun, termasuk kehilangan atau kerusakan data, yang timbul dari pemakaian atau ketidakmampuan memakai Aplikasi.

## 10. Perubahan

Pengembang dapat merilis versi baru Aplikasi dan memperbarui Syarat dan Ketentuan ini sewaktu-waktu. Ketentuan terbaru disertakan di setiap rilis dan dapat dibaca di Aplikasi melalui **Pengaturan > Tentang & ketentuan**. Dengan tetap memakai Aplikasi setelah pembaruan, Anda dianggap menyetujui ketentuan yang baru.

## 11. Hukum yang berlaku

Syarat dan Ketentuan ini diatur oleh dan ditafsirkan sesuai dengan hukum Republik Indonesia.

## 12. Kontak

Pertanyaan, saran, atau laporan masalah dapat disampaikan kepada Pengembang melalui GitHub: [github.com/Montsyy](https://github.com/Montsyy).
