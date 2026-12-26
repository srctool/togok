# Togok — Rencana pengembangan

Togok membantu developer Mac memahami apa yang memakan ruang, memilih apa yang bisa dibersihkan, dan memulihkan file jika masih dibutuhkan.

Rencana ini berangkat dari **v0.0.2**. Nomor versi menunjukkan urutan yang diusulkan dan bisa disesuaikan. Kerjakan satu kotak dalam satu waktu. Centang setelah hasilnya diuji.

**Berikutnya** — Tampilkan folder pengembangan yang terdeteksi dan izinkan pengguna memilih lokasi lain melalui Finder pada v0.0.4. Penyimpanannya sudah ada di `src/projects.rs`. Gunakan [audit visual](docs/audit-visual.md) sebagai konteks untuk keputusan desain sebelumnya.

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
- [ ] Tampilkan folder pengembangan yang terdeteksi dan izinkan pengguna memilih lokasi lain melalui Finder.
- [ ] Buat daftar proyek yang dapat ditandai aktif atau dilindungi. Sediakan pengaturan yang sama di Settings.
- [x] Simpan konfigurasi dari GUI tanpa menimpa aturan khusus dalam `config.toml`. Baca konfigurasi lama jika sudah ada.
- [ ] Tampilkan izin yang diperlukan, alasan permintaan, dan dampak jika ditolak. Sediakan tautan ke System Settings dan periksa ulang akses saat pengguna kembali.
- [ ] Ringkas hasil pemindaian pertama, termasuk lokasi yang belum bisa dibaca dan proyek yang dilindungi.

**Uji selesai** — Coba profil baru, konfigurasi lama dengan aturan khusus, dan pengguna yang menolak izin. Pastikan konfigurasi Togok Dev dan Togok tetap terpisah.

## v0.0.5 · Pembersihan berdasarkan proyek

**Prioritas tinggi** · Pengguna bisa menentukan proyek mana yang layak dibersihkan dan memahami dampaknya pada build berikutnya.

- [ ] Tambahkan pilihan **By Project** dan **By Technology** di Developer. Pisahkan cache bersama agar ukurannya tidak dihitung berulang.
- [ ] Tampilkan ukuran per proyek, aktivitas terakhir, serta rincian folder build dan dependensi.
- [ ] Gabungkan aktivitas Git dan perubahan file sumber untuk menyarankan proyek aktif. Beri pengguna kendali untuk menyematkan proyek yang jarang dibuka.
- [ ] Tampilkan alasan perlindungan seperti perubahan lokal, commit yang belum di-push, Git stash, dan file lokal yang diabaikan Git.
- [ ] Jelaskan dampak setiap pilihan, termasuk build ulang, kebutuhan internet, unduhan besar, dan risiko kehilangan data lokal.
- [ ] Sarankan perintah untuk membangun ulang dependensi berdasarkan manifest dan lockfile, termasuk pada monorepo. Tampilkan direktori kerjanya dan sediakan tombol salin.
- [ ] Tambahkan pilihan per komponen di Apps agar pengguna bisa membersihkan cache sambil mempertahankan aplikasi dan pengaturannya.

**Uji selesai** — Coba proyek aktif, repositori lama dengan pekerjaan lokal, proyek tanpa Git, serta monorepo dengan lockfile di folder induk. Pastikan rekomendasi menjelaskan alasannya dan tidak menjalankan perintah otomatis.

## v0.0.6 · Laporan hasil dan pemulihan Stash

**Prioritas tinggi** · Pengguna bisa memeriksa hasil setiap tindakan dan memulihkan file saat lokasi asal berubah.

- [ ] Tampilkan ruang kosong sebelum dan sesudah penghapusan di GUI, seperti pada CLI. Pisahkan perubahan ruang yang terukur dari ukuran item yang dihapus.
- [ ] Bedakan item yang dipindahkan ke Stash, dipulihkan, dihapus, dilewati, dan gagal. Tampilkan alasan lengkap serta tautan ke History.
- [ ] Tambahkan pencarian dan pratinjau item di Stash. Tampilkan ukuran dan umur setiap sesi.
- [ ] Tambahkan **Restore session** dengan ringkasan jumlah item, ukuran, dan lokasi tujuan.
- [ ] Tangani konflik lokasi asal dengan pilihan lewati, simpan keduanya, atau pulihkan ke folder lain. Pertahankan file yang lebih baru.
- [ ] Sediakan pengingat opsional untuk Stash lama beserta kapasitas yang masih terpakai. Penghapusan permanen tetap membutuhkan konfirmasi.

**Uji selesai** — Pindahkan folder build ke Stash, buat ulang folder tersebut, lalu pulihkan versi lama ke lokasi lain. Pastikan kedua versi tetap utuh dan riwayat mencatat hasilnya.

## v0.0.7 · Storage Explorer

**Prioritas menengah** · Pengguna bisa menelusuri penyebab disk penuh hingga ke file atau folder tertentu.

- [ ] Tampilkan disk internal dan eksternal beserta ruang terpakai dan ruang tersedia.
- [ ] Buat grafik interaktif yang terhubung dengan daftar folder terbesar. Sinkronkan pilihan, breadcrumb, dan tombol kembali.
- [ ] Tambahkan Quick Look dengan `Space` untuk file yang didukung di Explorer, Big files, dan Stash.
- [ ] Bedakan ukuran logis, penggunaan fisik, dan estimasi ruang yang bisa dibebaskan. Jelaskan ketidakpastian akibat hard link, klon APFS, dan snapshot.
- [ ] Tandai folder yang tidak dapat dibaca dan hasil pemindaian parsial agar pengguna memahami cakupan angka yang ditampilkan.

**Uji selesai** — Telusuri kapasitas dari disk hingga file, lihat pratinjau, lalu kembali tanpa kehilangan posisi. Periksa hasil pada folder dengan hard link dan akses terbatas.

## v0.0.8 · Perubahan storage dan menu bar

**Prioritas menengah** · Pengguna bisa mengetahui apa yang bertambah sejak pemindaian sebelumnya.

- [ ] Simpan ringkasan pemindaian secara lokal. Sediakan pengaturan retensi dan hapus riwayat pengukuran.
- [ ] Bandingkan dua pemindaian dengan cakupan setara. Tampilkan pertumbuhan terbesar per proyek, cache, dan kategori.
- [ ] Tambahkan menu bar opsional berisi ruang kosong, ukuran Stash, waktu scan terakhir, dan pintasan ke hasil.
- [ ] Sediakan pengingat kapasitas rendah yang bisa diatur dan dimatikan. Ukur konsumsi CPU, memori, dan energi saat idle.

**Uji selesai** — Setelah dua pemindaian, pengguna bisa menemukan folder yang tumbuh paling besar. Saat monitoring dimatikan, pastikan tidak ada pemindaian berkala.

## v1.0.0 · Identitas, kepercayaan, dan distribusi

**Target rilis stabil** · Pengguna bisa memahami, memasang, memperbarui, dan meminta bantuan untuk Togok.

- [ ] Pertajam ikon dan identitas visual Togok. Pertahankan perbedaan yang jelas antara ikon Dev dan Production.
- [ ] Evaluasi pesan produk *The Mac cleaner built for developers. Know what you remove. Keep what matters.*
- [ ] Buat halaman About berisi versi, lisensi, tautan dukungan, dan cara melaporkan masalah.
- [ ] Siapkan halaman produk, dokumentasi privasi, penjelasan izin, dan panduan pemulihan.
- [ ] Perbarui screenshot README dan tulis catatan rilis yang menjelaskan dampak perubahan bagi pengguna.
- [ ] Siapkan DMG universal dan uji instalasi, pembaruan, serta pemulihan jika update gagal.
- [ ] Saat anggaran tersedia, gunakan Developer ID dan notarization untuk distribusi publik. Selama masih ad-hoc, jelaskan proses instalasi dengan jujur.
- [ ] Uji versi rilis pada Apple Silicon dan Intel, termasuk saat Togok Dev terpasang di Mac yang sama.

**Uji selesai** — Mulai dari paket unduhan pada profil baru. Jalankan alur instalasi, scan, Stash, Restore, dan update menggunakan data contoh.

## Prinsip yang dipertahankan

- Scan hanya membaca data. Item yang perlu ditinjau tetap dipilih sendiri oleh pengguna.
- Nol pilihan berarti nol sasaran. Periksa ulang perlindungan tepat sebelum memindahkan file.
- Stash masih menggunakan ruang disk. Penghapusan permanen selalu meminta konfirmasi.
- Lindungi proyek aktif, pekerjaan lokal, dan data kedua profil. Gunakan HOME sementara untuk tes yang memindahkan atau menghapus file.
- Pertahankan CLI, aturan yang bisa dikustomisasi, dan History saat mengembangkan GUI.

## Referensi pembanding

- [CleanMyMac Smart Care](https://macpaw.com/support/cleanmymac/knowledgebase/smart-care) — alur scan, rekomendasi, dan tinjauan hasil.
- [DaisyDisk](https://daisydiskapp.com/) — navigasi visual, pratinjau, dan perhitungan kapasitas.
- [App Cleaner & Uninstaller](https://nektony.com/help/app-cleaner/getting-started) — pemilihan komponen aplikasi.
- [Sweep](https://sweep.qubixcode.com/) — aktivitas proyek dan petunjuk membangun ulang dependensi.
- [Dokumentasi Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) — notarization untuk distribusi macOS.
