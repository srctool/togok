# Togok — Rencana pengembangan

Togok membantu developer Mac memahami apa yang memakan ruang, memilih apa yang bisa dibersihkan, dan memulihkan file jika masih dibutuhkan.

Rencana ini berangkat dari **v0.0.2**. Nomor versi menunjukkan urutan yang diusulkan dan bisa disesuaikan. Kerjakan satu kotak dalam satu waktu. Centang setelah hasilnya diuji.

**Berikutnya** · Dua syarat rilis masih terbuka. Mac ini belum memiliki identitas Developer ID Application. Paket sudah diuji di Apple Silicon dan melalui Rosetta, tetapi belum di Mac Intel. Lihat [hasil uji dan langkah verifikasi rilis](docs/rilis-macos.md).

## v0.0.3 · Tampilan dan interaksi macOS

**Prioritas tinggi** · Pengguna bisa menemukan tindakan utama dan memeriksa sasarannya tanpa berpindah-pindah halaman.

### Tampilan

- [x] Pindahkan **Scan again** ke toolbar Overview. Letakkan **Move to Stash** di kanan bawah bersama jumlah dan ukuran pilihan, konsisten dengan Developer.
- [x] Tampilkan kolom **Selected** dan **Available** di Developer. Ratakan angka ke kanan dan gunakan angka berlebar tetap agar kapasitas mudah dibandingkan.
- [x] Kelompokkan navigasi di sidebar dan tempatkan Settings di bagian bawah. Pertahankan indikator kapasitas disk dan tampilkan versi aplikasi di baris paling bawah.
- [x] Perjelas arti cincin Overview sebagai komposisi pilihan. Pastikan sorotan kategori, legenda, dan total mengacu pada item yang sama.
- [x] Seragamkan hierarki judul, teks sekunder, ikon, jarak, dan warna status di mode terang dan gelap. Sertakan label untuk status penting.
- [x] Bedakan kondisi belum dipindai, sedang dipindai, hasil kosong, dan akses dibatasi. Berikan tindakan lanjutan yang sesuai.
- [x] Tinjau animasi perubahan data, dukungan Reduce Motion, fokus keyboard, dan label VoiceOver. [Hasil audit dan batas dukungan VoiceOver](docs/audit-aksesibilitas.md).

### Navigasi dan kontrol

- [x] Tambahkan pencarian nama dan path, filter status, serta pengurutan ukuran, nama, dan tanggal. Mulai dari Big files dan Apps.
- [x] Tambahkan menu klik kanan untuk Show in Finder, Copy Path, dan Exclude sesuai konteks.
- [x] Dukung seleksi dengan Shift dan Command. Jelaskan cakupan pilihan ketika daftar difilter.
- [x] Lengkapi menu macOS dengan Settings (`⌘,`), Scan again (`⌘R`), Find (`⌘F`), dan navigasi halaman (`⌘1–9`).
- [x] Hubungkan `⌘A` ke pilihan yang diizinkan pada daftar aktif, `⌘Return` ke Show in Finder, dan `⌘Z` ke tindakan yang bisa dibatalkan.
- [x] Ingat ukuran dan posisi jendela. Pastikan jendela tetap terlihat setelah monitor dilepas.

**Uji selesai** — Di jendela 800 × 480 dan ukuran normal, pilih beberapa item, ubah filter, lalu lepas pilihan terakhir. Periksa jumlah, ukuran, dan status tombol sebelum menjalankan tindakan.

## v0.0.4 · Pengaturan awal dan izin

**Prioritas tinggi** · Pengguna baru bisa melindungi proyek aktif dan menyelesaikan pemindaian pertama tanpa Terminal.

- [x] Buat layar sambutan singkat yang menjelaskan Scan, Stash, Restore, dan Delete. Sediakan pilihan untuk melewatinya.
- [x] Tampilkan folder pengembangan yang terdeteksi dan izinkan pengguna memilih lokasi lain melalui Finder.
- [x] Buat daftar proyek yang dapat ditandai aktif atau dilindungi. Sediakan pengaturan yang sama di Settings.
- [x] Simpan konfigurasi dari GUI tanpa menimpa aturan khusus dalam `config.toml`. Baca konfigurasi lama jika sudah ada.
- [x] Tampilkan izin yang diperlukan, alasan permintaan, dan dampak jika ditolak. Sediakan tautan ke System Settings dan periksa ulang akses saat pengguna kembali.
- [x] Ringkas hasil pemindaian pertama, termasuk lokasi yang belum bisa dibaca dan proyek yang dilindungi.

**Uji selesai** — Coba profil baru, konfigurasi lama dengan aturan khusus, dan pengguna yang menolak izin. Pastikan konfigurasi Togok Dev dan Togok tetap terpisah.

## v0.0.5 · Pembersihan berdasarkan proyek

**Prioritas tinggi** · Pengguna bisa menentukan proyek mana yang layak dibersihkan dan memahami dampaknya pada build berikutnya.

- [x] Tambahkan pilihan **By Project** dan **By Technology** di Developer. Pisahkan cache bersama agar ukurannya tidak dihitung berulang.
- [x] Tampilkan ukuran per proyek, aktivitas terakhir, serta rincian folder build dan dependensi.
- [x] Gabungkan aktivitas Git dan perubahan file sumber untuk menyarankan proyek aktif. Beri pengguna kendali untuk menyematkan proyek yang jarang dibuka.
- [x] Tampilkan alasan perlindungan seperti perubahan lokal, commit yang belum di-push, Git stash, dan file lokal yang diabaikan Git.
- [x] Izinkan pengguna memilih beberapa folder induk proyek saat pengaturan awal dan mengelola daftarnya di Settings. Saat memindai proyek di **Developer**, telusuri semua folder induk yang dipilih. Jika lokasi saling tumpang tindih, hitung setiap proyek hanya sekali.
- [x] Jelaskan dampak setiap pilihan, termasuk build ulang, kebutuhan internet, unduhan besar, dan risiko kehilangan data lokal.
- [x] Sarankan perintah untuk membangun ulang dependensi berdasarkan manifest dan lockfile, termasuk pada monorepo. Tampilkan direktori kerjanya dan sediakan tombol salin.
- [x] Tambahkan tombol **Commit** dengan dropdown di rincian proyek, berdampingan dengan peringatan Git. Pilihannya **Commit**, **Commit & Push**, dan **Commit, Sync & Push**, yang mengambil perubahan dari remote sebelum push. Tampilkan file yang ikut dan minta pesan commit sebelum menjalankannya. Jika push gagal, pertahankan commit lokal dan jelaskan langkah berikutnya.
- [x] Saat **Commit, Sync & Push** menemukan konflik, berhenti sebelum push dan tampilkan daftar file yang bentrok. Untuk setiap file, sediakan **Keep Mine**, **Use Remote**, dan **Open in Editor**. Aktifkan **Continue & Push** setelah semua file selesai dan tidak ada penanda konflik yang tersisa.
- [x] Sediakan **Abort Sync** untuk kembali ke keadaan sebelum sync, dengan commit lokal dan perubahan yang belum di-commit tetap utuh. Jika Togok ditutup di tengah konflik, kenali sync yang belum selesai saat proyek dibuka lagi, lalu tawarkan untuk melanjutkan atau membatalkannya. Jika remote berubah lagi sebelum push, ulangi sync dan jangan gunakan force push.

**Uji selesai** — Coba proyek aktif, repositori lama dengan pekerjaan lokal, proyek tanpa Git, serta monorepo dengan lockfile di folder induk. Pastikan rekomendasi menjelaskan alasannya dan tidak menjalankan perintah otomatis. Di repositori uji, coba ketiga pilihan commit, termasuk saat remote belum ada dan remote lebih baru. Untuk konflik, coba file teks, file biner, dan file yang dihapus di salah satu sisi, lalu selesaikan, batalkan, dan tutup Togok di tengah proses. Pastikan tidak ada commit atau perubahan lokal yang hilang.

### Apps · Uninstall dan pembersihan file sisa

Gabungkan pencarian file terkait ala Pearcleaner dengan pemindaian ulang setelah uninstall ala Revo Uninstaller. Pengguna memilih komponen yang ingin dibersihkan di setiap tahap.

- [x] Di **Apps → Installed**, pisahkan **Uninstall** dari **Bersihkan data** agar pengguna bisa membersihkan cache tanpa memindahkan aplikasi atau pengaturannya.
- [x] Sebelum uninstall, catat bundle ID dan kelompokkan file terkait menurut jenisnya, termasuk cache, log, preferensi, Application Support, container, dan Launch Agents. Tampilkan path, ukuran, alasan kecocokan, dan total ukuran pilihan.
- [x] Lindungi data yang masih dipakai aplikasi lain, termasuk Group Containers bersama. Jangan pilih otomatis dokumen pengguna atau file yang hanya cocok berdasarkan nama.
- [x] Minta pengguna menutup aplikasi yang masih berjalan. Jika tersedia, tawarkan uninstaller resmi dan jelaskan bahwa Stash tidak bisa membatalkan tindakan uninstaller tersebut. Untuk uninstall langsung, pindahkan aplikasi dan komponen yang dikonfirmasi ke Stash dalam satu sesi.
- [x] Setelah aplikasi terhapus, pindai ulang berdasarkan identitas yang dicatat tadi. Tampilkan file tersisa di **Apps → Removed**, jelaskan item yang dilewati atau memerlukan izin, lalu minta konfirmasi terpisah sebelum memindahkan pilihan tambahan ke Stash.

**Uji selesai** — Coba pembersihan cache saja, uninstall langsung, dan uninstall lewat alat resmi. Gunakan dua aplikasi dari vendor yang sama. Pastikan data bersama tetap utuh, pembatalan tahap kedua membiarkan file sisa di tempatnya, dan sesi uninstall langsung bisa dipulihkan dari Stash.

## v0.0.6 · Laporan hasil dan pemulihan Stash

**Prioritas tinggi** · Pengguna bisa memeriksa hasil setiap tindakan dan memulihkan file saat lokasi asal berubah.

- [x] Tampilkan ruang kosong sebelum dan sesudah penghapusan di GUI, seperti pada CLI. Pisahkan perubahan ruang yang terukur dari ukuran item yang dihapus.
- [x] Bedakan item yang dipindahkan ke Stash, dipulihkan, dihapus, dilewati, dan gagal. Tampilkan alasan lengkap serta tautan ke History.
- [x] Tambahkan pencarian dan pratinjau item di Stash. Tampilkan ukuran dan umur setiap sesi.
- [x] Tambahkan **Restore session** dengan ringkasan jumlah item, ukuran, dan lokasi tujuan.
- [x] Tangani konflik lokasi asal dengan pilihan lewati, simpan keduanya, atau pulihkan ke folder lain. Pertahankan file yang lebih baru.
- [x] Sediakan pengingat opsional untuk Stash lama beserta kapasitas yang masih terpakai. Penghapusan permanen tetap membutuhkan konfirmasi.

**Uji selesai** — Pindahkan folder build ke Stash, buat ulang folder tersebut, lalu pulihkan versi lama ke lokasi lain. Pastikan kedua versi tetap utuh dan riwayat mencatat hasilnya.

## v0.0.7 · Storage Explorer

**Prioritas menengah** · Pengguna bisa menelusuri penyebab disk penuh hingga ke file atau folder tertentu.

- [x] Tampilkan disk internal dan eksternal beserta ruang terpakai dan ruang tersedia.
- [x] Buat grafik interaktif yang terhubung dengan daftar folder terbesar. Sinkronkan pilihan, breadcrumb, dan tombol kembali.
- [x] Tambahkan Quick Look dengan `Space` untuk file yang didukung di Explorer, Big files, dan Stash.
- [x] Bedakan ukuran logis, penggunaan fisik, dan estimasi ruang yang bisa dibebaskan. Jelaskan ketidakpastian akibat hard link, klon APFS, dan snapshot.
- [x] Tandai folder yang tidak dapat dibaca dan hasil pemindaian parsial agar pengguna memahami cakupan angka yang ditampilkan.

**Uji selesai** — Telusuri kapasitas dari disk hingga file, lihat pratinjau, lalu kembali tanpa kehilangan posisi. Periksa hasil pada folder dengan hard link dan akses terbatas.

## v0.0.8 · Perubahan storage dan menu bar

**Prioritas menengah** · Pengguna bisa mengetahui apa yang bertambah sejak pemindaian sebelumnya.

- [x] Simpan ringkasan pemindaian secara lokal. Sediakan pengaturan retensi dan hapus riwayat pengukuran.
- [x] Bandingkan dua pemindaian dengan cakupan setara. Tampilkan pertumbuhan terbesar per proyek, cache, dan kategori.
- [x] Tambahkan menu bar opsional berisi ruang kosong, ukuran Stash, waktu scan terakhir, dan pintasan ke hasil.
- [x] Sediakan pengingat kapasitas rendah yang bisa diatur dan dimatikan. Ukur konsumsi CPU, memori, dan energi saat idle.

**Uji selesai** — Setelah dua pemindaian, pengguna bisa menemukan folder yang tumbuh paling besar. Saat monitoring dimatikan, pastikan tidak ada pemindaian berkala. [Hasil pengukuran idle](docs/idle.md).

## v1.0.0 · Identitas, kepercayaan, dan distribusi

**Target rilis stabil** · Pengguna bisa memahami, memasang, memperbarui, dan meminta bantuan untuk Togok.

- [x] Pertajam ikon dan identitas visual Togok. Pertahankan perbedaan yang jelas antara ikon Dev dan Production.
- [x] Evaluasi pesan produk *The Mac cleaner built for developers. Know what you remove. Keep what matters.* [Hasil evaluasi](docs/pesan-produk.md).
- [x] Buat halaman About berisi versi, lisensi, tautan dukungan, dan cara melaporkan masalah.
- [x] Siapkan halaman produk, dokumentasi privasi, penjelasan izin, dan panduan pemulihan.
- [x] Perbarui screenshot README dan tulis catatan rilis yang menjelaskan dampak perubahan bagi pengguna.
- [x] Siapkan DMG universal dan uji instalasi, pembaruan, serta pemulihan jika update gagal.
- [ ] Saat anggaran tersedia, gunakan Developer ID dan notarization untuk distribusi publik. Selama masih ad-hoc, jelaskan proses instalasi dengan jujur.
- [ ] Uji versi rilis pada Apple Silicon dan Intel, termasuk saat Togok Dev terpasang di Mac yang sama.

**Uji selesai** — Mulai dari paket unduhan pada profil baru. Jalankan alur instalasi, scan, Stash, Restore, dan update menggunakan data contoh.

## Prinsip yang dipertahankan

- Scan hanya membaca data. Item yang perlu ditinjau tetap dipilih sendiri oleh pengguna.
- Nol pilihan berarti nol sasaran. Periksa ulang perlindungan tepat sebelum memindahkan file.
- Stash masih menggunakan ruang disk. Penghapusan permanen selalu meminta konfirmasi.
- Lindungi proyek aktif, pekerjaan lokal, dan data kedua profil. Gunakan HOME sementara untuk tes yang memindahkan atau menghapus file.
- Pertahankan CLI, aturan yang bisa dikustomisasi, dan History saat mengembangkan GUI.

## Aturan copywriting

Teks pengguna ditulis lewat `t!` (bahasa Inggris, ringkas, aktif, tanpa basa-basi pemasaran). Aturan berlaku untuk teks baru maupun perubahan lama.

- Hindari em dash (—) dan en dash (–). Pakai koma, titik, titik dua, tanda hubung (-), atau pemisah · sesuai konteks.
- Elipsis UI memakai … (satu karakter), bukan tiga titik; elipsis di output CLI boleh tetap `...`.
- Istilah tetap satu untuk satu konsep dan sama dengan label tombol: Stash, Scan again, Move to Stash, Needs review, Projects, Excluded, History, Settings, Terminal. Jangan berganti sinonim antarhalaman.
- Janji keamanan (mis. Nothing was moved or deleted) jangan diperhalus atau diganti maknanya.
- Label tombol: Title Case, pendek. Kalimat penjelas: huruf awal kapital, tanpa tanda seru.
- Jangan mengubah arti, urutan, atau janji saat merapikan kalimat. Preferensi yang dinilai terlalu kaku dibiarkan; yang dirapikan hanya yang jelas kaku, comma splice, atau salah tata bahasa.
- Teks juga dipakai sebagai id/selector di tes UI: setelah mengubah teks, jalankan `cargo test --locked`.

## Referensi pembanding

- [CleanMyMac Smart Care](https://macpaw.com/support/cleanmymac/knowledgebase/smart-care) — alur scan, rekomendasi, dan tinjauan hasil.
- [DaisyDisk](https://daisydiskapp.com/) — navigasi visual, pratinjau, dan perhitungan kapasitas.
- [App Cleaner & Uninstaller](https://nektony.com/help/app-cleaner/getting-started) — pemilihan komponen aplikasi.
- [Pearcleaner](https://github.com/alienator88/Pearcleaner) — uninstall aplikasi macOS dan pencarian file yang tertinggal.
- [Revo Uninstaller](https://www.revouninstaller.com/products/revo-uninstaller-free/) — penggunaan uninstaller bawaan sebelum memindai file sisa.
- [Sweep](https://sweep.qubixcode.com/) — aktivitas proyek dan petunjuk membangun ulang dependensi.
- [Dokumentasi Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) — notarization untuk distribusi macOS.
