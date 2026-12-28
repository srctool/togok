# Verifikasi rilis macOS

Paket lokal versi 0.1.0 memakai Developer ID Application. Notarization belum selesai.
Build standar GitHub Actions memakai tanda tangan ad hoc. Versi mengikuti `Cargo.toml`.
Belum ada publikasi rilis atau penggantian aplikasi di Applications.
Proyek berlisensi GNU GPLv3. About menampilkan lisensi tersebut.

## Hasil pengujian lokal

| Lingkungan | Hasil |
| --- | --- |
| Apple Silicon | Biner universal memuat arm64 dan x86_64. Tanda tangan kedua arsitektur valid. ZIP dan salinan dari DMG berhasil menjalankan `--version` dan `--help`. |
| Production berdampingan dengan Dev | Di HOME sementara, CLI Production memindai dan memindahkan folder contoh ke Stash. CLI Dev melihat Stash kosong. Restore dari Production mengembalikan isi file persis seperti semula. Riwayat hanya muncul di profil Production. |
| Dua GUI aktif bersamaan | Di macOS 27.2.1, Production dari ZIP dibuka bersama Dev arm64 dalam satu HOME sementara. WindowServer melaporkan satu jendela untuk setiap proses. Setiap profil menyimpan satu hasil scan yang hanya memuat proyek contohnya sendiri. Hasil sama saat Production dijalankan dalam mode arm64 dan x86_64 melalui Rosetta. |
| Quick Look | Pada percobaan pertama proses pratinjau berhenti lebih awal. Pada pengulangan, `qlmanage -p` membuka jendela untuk PNG di jalur Stash sementara dan checksum berkas tetap sama. Tes UI memeriksa penerusan path ketika Space ditekan secara terpisah. |
| Pembaruan | Server HTTP lokal menyediakan ZIP asli dan checksum. Perubahan pada paket setelah unduh menggagalkan instalasi. Aplikasi contoh lama dan isi Stash tetap utuh. Unduh ulang dan instalasi berhasil. |
| Rosetta | Biner x86_64 dari ZIP terakhir berhasil menjalankan Scan, Stash, dan Restore di Apple Silicon bersama Dev. Kedua arsitektur lulus pemeriksaan tanda tangan, versi dan bantuan tanpa membuat profil. |
| Developer ID | Tanda tangan Developer ID Application dan timestamp Apple pada DMG dan kedua arsitektur aplikasi valid. Kedua biner memakai hardened runtime. Tes ZIP, pemulihan update dan dua GUI diulang pada paket bertanda tangan. |

Tes paket memakai data buatan dan menjalankan biner dari bundle sementara. Uji GUI lokal
memakai salinan bundle Dev dengan biner debug dari kode yang sama. Tes ini belum
mencakup pembukaan unduhan lewat Finder dengan Gatekeeper atau penelusuran disk eksternal fisik.

## Mengulang pengujian

Jalankan dari root repo dengan Rust, Xcode Command Line Tools dan Python 3.9+ pada macOS.
Skrip memasang alat dari `scripts/dmg-requirements.txt` di lingkungan virtual
sementara. Unduhan awal membutuhkan akses ke PyPI. Aplikasi tidak memerlukan Python.
Biarkan `TARGETS` tidak disetel agar kedua arsitektur dibangun. Pilih satu mode
pengemasan. Setiap mode menulis nama berkas yang sama di `dist/` dan akan
menggantikan hasil sebelumnya setelah verifikasi berhasil.

| Perintah | Hasil |
| --- | --- |
| `./scripts/package-macos.sh` | Paket ad hoc untuk pengujian lokal atau CI |
| `./scripts/package-macos.sh --sign` | Tanda tangan Developer ID dan timestamp untuk uji lokal tanpa mengunggah paket ke Apple |
| `./scripts/package-macos.sh --notarize` | Tanda tangan Developer ID, pengiriman ke Apple, pemasangan tiket dan pemeriksaan Gatekeeper |

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test --locked
cargo test --locked --features production --test channel
./scripts/package-macos.sh
cargo test --locked --test channel --test commands --test update -- --ignored packaged_
```

DMG menyimpan ikon volume berlogo Togok dan latar installer untuk layar biasa dan Retina.
Skrip juga memasang ikon pada file DMG lokal. Finder menyimpan ikon file sebagai
metadata yang bisa hilang saat diunggah. Setelah DMG dibuka, ikon volume dan tata
letak installer tetap tersedia. Untuk memeriksanya, buka DMG di Finder dan pastikan
panah mengarah dari Togok di kiri ke Applications di kanan.

Skrip memasang DMG hanya-baca, memeriksa ikon volume, latar dan pintasan Applications,
menyalin aplikasi ke direktori sementara, lalu melepas DMG.
Untuk mengulangi pemeriksaan tanpa membangun ulang, jalankan
`./scripts/verify-dmg.sh dist/Togok-0.2.1-macos-universal.dmg dist/Togok-0.2.1-macos-universal.zip`.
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
   atau berbahaya. Untuk distribusi dengan Developer ID, minta Account Holder
   [menerbitkan Developer ID Application](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/).
   Periksa ketersediaan identitas beserta kunci privat melalui `security find-identity -v -p codesigning`.
   Buat profil lewat `xcrun notarytool store-credentials togok-notary` di Terminal
   dan isi kredensial pada prompt lokal. Lihat [panduan profil Keychain Apple](https://developer.apple.com/documentation/technotes/tn3147-migrating-to-the-latest-notarization-tool)
   dan [panduan notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).
   Setel `TOGOK_DEVELOPER_ID` ke nama lengkap identitas untuk kedua mode bertanda tangan.
   Untuk notarization, setel `TOGOK_NOTARY_PROFILE` ke nama profil Keychain.
   Jalankan `./scripts/package-macos.sh --notarize` hanya jika pengiriman
   paket ke Apple sudah diizinkan. Skrip mengirim ZIP lalu DMG, menunggu penerimaan
   dan memeriksa tiket masing-masing. Periksa ulang paket hasilnya pada profil baru
   dan sesuaikan keterangan tanda tangan di dokumentasi sebelum publikasi.
   Workflow Release menandatangani dan mengnotarasi paket otomatis bila secrets
   `DEV_ID_CERTIFICATE` (P12 Developer ID Application di-encode base64),
   `DEV_ID_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_ID_PASSWORD` (kata sandi
   khusus app), dan `APPLE_TEAM_ID` terpasang di repo GitHub. Verifikasi paket
   pada runner arm64 dan x86_64 memakai `spctl` dan `stapler validate` saat
   `DEV_ID_CERTIFICATE` terisi. Tanpa secrets tersebut, workflow membuat
   paket ad hoc.
2. **Mac Intel.** Workflow Release menyediakan dua pekerjaan `verify-package` untuk
   artefak yang sama pada runner arm64 dan x86_64. Eksekusi manual tanpa tag tidak
   menerbitkan rilis. Workflow belum dijalankan untuk perubahan ini. Catat hasil
   kedua runner dan pastikan aplikasi dapat dibuka bersama Togok Dev pada setiap
   arsitektur sebelum menutup butir ini.

Jika pembaruan gagal sebelum penggantian, buka aplikasi lama dan coba unduh ulang.
Jika aplikasi baru gagal dibuka, tutup Togok lalu ganti hanya `Togok.app` dengan
salinan terakhir yang berfungsi. Pertahankan `~/.togok` dan `~/.togok-dev`.
