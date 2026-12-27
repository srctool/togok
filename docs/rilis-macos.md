# Verifikasi rilis macOS

Paket lokal versi 0.1.0 memakai tanda tangan ad hoc. Versi mengikuti `Cargo.toml`.
Belum ada publikasi, pengiriman ke Apple, atau penggantian aplikasi di Applications.
Proyek belum menetapkan lisensi. About menampilkan status tersebut.

## Hasil pengujian lokal

| Lingkungan | Hasil |
| --- | --- |
| Apple Silicon | Biner universal memuat arm64 dan x86_64. Tanda tangan kedua arsitektur valid. ZIP dan salinan dari DMG berhasil menjalankan `--version` dan `--help`. |
| Production berdampingan dengan Dev | Di HOME sementara, CLI Production memindai dan memindahkan folder contoh ke Stash. CLI Dev melihat Stash kosong. Restore dari Production mengembalikan isi file persis seperti semula. Riwayat hanya muncul di profil Production. |
| Pembaruan | Server HTTP lokal menyediakan ZIP asli dan checksum. Perubahan pada paket setelah unduh menggagalkan instalasi. Aplikasi contoh lama dan isi Stash tetap utuh. Unduh ulang dan instalasi berhasil. |
| Rosetta | Biner x86_64 dari ZIP terakhir berhasil menjalankan Scan, Stash, dan Restore di Apple Silicon bersama Dev. Kedua arsitektur lulus pemeriksaan tanda tangan, versi dan bantuan tanpa membuat profil. |
| Developer ID | Tidak ada identitas Developer ID Application yang valid di Keychain lokal. Skrip menolak konfigurasi yang tidak lengkap. Jalur pengiriman ke Apple belum diuji. |

Tes paket memakai data buatan dan menjalankan biner dari bundle sementara. Tes ini belum
mencakup pembukaan unduhan lewat Finder dengan Gatekeeper, tampilan jendela Quick Look,
atau penelusuran disk eksternal fisik.

## Mengulang pengujian

Jalankan dari root repo dengan Rust dan Xcode Command Line Tools pada macOS.
Biarkan `TARGETS` tidak disetel agar kedua arsitektur dibangun.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test --locked
cargo test --locked --features production --test channel
./scripts/package-macos.sh
cargo test --locked --test channel --test commands --test update -- --ignored packaged_
```

Skrip memasang DMG hanya-baca, menyalin aplikasi ke direktori sementara, lalu melepas DMG.
Untuk mengulangi pemeriksaan tanpa membangun ulang, jalankan
`./scripts/verify-dmg.sh dist/Togok-0.1.0-macos-universal.dmg dist/Togok-0.1.0-macos-universal.zip`.
Skrip membandingkan isi kedua bundle lalu memeriksa tanda tangan dan menjalankan masing-masing aplikasi.
Tes paket membutuhkan ZIP yang dibuat dari versi yang sama dengan kode sumber.
Untuk memeriksa tanda tangan, arsitektur, versi dan bantuan saja, gunakan
`cargo test --locked --test channel -- --ignored packaged_identity`.
Untuk memeriksa jalur Intel di Apple Silicon dengan Rosetta, jalankan
`TOGOK_TEST_ARCH=x86_64 cargo test --locked --test commands -- --ignored packaged_scan`.

Untuk menghasilkan dan memeriksa checksum kedua berkas versi saat ini, jalankan

```sh
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
(
  cd dist || exit 1
  base="Togok-$version-macos-universal"
  shasum -a 256 "$base.dmg" "$base.zip" > SHA256SUMS.txt &&
    shasum -a 256 -c SHA256SUMS.txt
)
```

## Dua syarat yang masih terbuka

1. **Developer ID dan notarization.** Paket ad hoc tidak mengidentifikasi penerbit.
   Ikuti [panduan Apple untuk membuka aplikasi](https://support.apple.com/en-us/102445)
   dan periksa sumber unduhan. Jangan lanjutkan jika macOS melaporkan aplikasi rusak
   atau berbahaya. Untuk distribusi dengan Developer ID, siapkan sertifikat beserta
   kunci privat dan profil Keychain sesuai [panduan notarization Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).
   Setel `TOGOK_DEVELOPER_ID` ke nama lengkap identitas dan `TOGOK_NOTARY_PROFILE`
   ke nama profil. Jalankan `./scripts/package-macos.sh --notarize` hanya jika pengiriman
   paket ke Apple sudah diizinkan. Skrip mengirim ZIP lalu DMG, menunggu penerimaan
   dan memeriksa tiket masing-masing. Periksa ulang paket hasilnya pada profil baru
   dan sesuaikan keterangan tanda tangan di dokumentasi sebelum publikasi.
   Workflow GitHub saat ini tetap membuat paket ad hoc.
2. **Mac Intel.** Workflow Release menyediakan dua pekerjaan `verify-package` untuk
   artefak yang sama pada runner arm64 dan x86_64. Eksekusi manual tanpa tag tidak
   menerbitkan rilis. Workflow belum dijalankan untuk perubahan ini. Catat hasil
   kedua runner dan pastikan aplikasi dapat dibuka bersama Togok Dev pada setiap
   arsitektur sebelum menutup butir ini.

Jika pembaruan gagal sebelum penggantian, buka aplikasi lama dan coba unduh ulang.
Jika aplikasi baru gagal dibuka, tutup Togok lalu ganti hanya `Togok.app` dengan
salinan terakhir yang berfungsi. Pertahankan `~/.togok` dan `~/.togok-dev`.
