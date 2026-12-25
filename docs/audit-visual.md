# Audit visual Togok

**Revisi yang diperiksa · `2b8cf8d`**

**Keputusan desain · Dahulukan kejelasan sasaran dan hasil sebelum mengubah gaya visual.**

Togok paling meyakinkan ketika menjelaskan *kenapa* suatu item muncul. Di Big files, misalnya, pengguna diberi tahu bahwa build Android berikutnya akan lebih lambat dan memerlukan internet. Togok paling lemah ketika banyak item diringkas menjadi satu angka. Informasi yang tadinya membantu mengambil keputusan bisa hilang tepat sebelum pengguna menekan tombol.

## Dasar penilaian

- **Gambar** — Enam tangkapan layar di dokumentasi memakai data contoh dari revisi `790e9ca`. Komposisi, jarak, dan arah baca bisa dinilai dari sini. Footer, status aplikasi aktif, animasi, dan sebagian kontrol sudah berubah sejak gambar dibuat.
- **Kode** — Pemeriksaan atas aturan yang membentuk tampilan, pilihan, status, dan dialog di GPUI. Angka ukuran memakai satuan logis kode. Rasio kontras dihitung dari warna sumber tanpa antialiasing, bukan diukur dari gambar.
- **Uji** — Pemindaian CLI dengan HOME sementara menghasilkan 11 kandidat sebesar 28 MB. Enam item aman berjumlah 14 MB, lima item tinjauan berjumlah 14 MB. Ada 2 MB tambahan yang hanya berupa informasi. Tiga tes perilaku di bagian akhir lulus.
- **Batas** — Izin Computer Use tidak tersedia. Interaksi di jendela native, pembaca layar, pemotongan aktual saat resize, dan kenyamanan animasi belum terverifikasi. Penilaian ini bersifat heuristik. Tidak ada data observasi pengguna.

**P0** berarti cakupan tindakan bisa disalahpahami, **P1** berarti status atau perbandingan sulit dibaca, **P2** berarti penyempurnaan setelah informasi benar. Prioritas ini merupakan penilaian desain.

## 1 · Stash harus membuat keputusan permanen mudah diperiksa

[Contoh visual Stash](images/stash.png) · [Logika sasaran dan dialog](../src/ui/pages/quarantine.rs#L91) · [Dialog umum](../src/ui/dialog.rs#L28)

### P0 · Centang terakhir membalik arti seleksi

Dengan empat dari dua belas item dicentang, footer menunjukkan empat sasaran. Jika tinggal satu, tombol berlaku untuk satu. Begitu centang terakhir dilepas, kedua tombol berlaku untuk dua belas item. Tulisan berubah menjadi *All 12 items* dan angka tombol ikut berubah. Daftar di atasnya justru menunjukkan dua belas lingkaran kosong.

Delete masih meminta konfirmasi. Restore massal langsung dimulai. Konfirmasi membatasi risiko penghapusan, tetapi tidak menyelesaikan konflik antara bentuk kontrol dan arti tindakan. Tombol merah juga menjadi objek paling mencolok saat pengguna baru masuk untuk mencari satu file yang ingin dikembalikan.

**Keputusan** — Nol centang selalu berarti nol sasaran. Tampilkan *Select all 12* secara eksplisit. Aktifkan Restore dan Delete setelah ada pilihan. Gunakan tombol berlabel *Delete 4…* di daftar dan *Delete permanently* di dialog. Pertahankan Restore per baris. Jika ada pengguna yang sering mengosongkan Stash, ukur biaya satu klik tambahan dibandingkan dengan perubahan cakupan otomatis.

### P0 · Peringatan terputus di tengah alur

Di Old projects, pekerjaan lokal yang belum tersimpan di remote mendapat peringatan. Status `berisiko` ikut disimpan. Di daftar Stash, satu-satunya penanda masalah per item yang tampak di kode adalah *partly deleted*. Peringatan pekerjaan lokal muncul kembali saat konfirmasi Delete, dengan maksimal lima path dan ringkasan sisanya. Dialog mengelompokkan barang berdasarkan jenis lintas sesi. Dua proyek bernama serupa dari tanggal berbeda makin sulit dicocokkan.

**Keputusan** — Tampilkan *Local-only work* di baris dan jumlahnya pada grup terlipat. Pertahankan peringatan dan jalur lengkap yang bisa dibuka di dialog. Untuk satu item, tampilkan nama dan lokasi persisnya. Untuk banyak item, pertahankan tanggal sesi dan rincian yang bisa diperiksa. Jangan pindahkan aksi hapus permanen ke bagian atas sebagai ajakan utama.

### P1 · Nama pembeda bisa hilang

Pada contoh Xcode, tiga baris mengulang `~/Library/Developer/Xcode/DerivedData/`. Justru bagian di ujung yang membedakan ShopApp dari NotesApp. Komponen menebalkan segmen terakhir, tetapi pembungkus Stash bisa memotong ujung teks. Untuk jalur seperti `…/ledger-cli/target` dan `…/other/target`, nama terakhir saja pun belum cukup.

**Keputusan** — Dahulukan *ledger-cli / target*, tampilkan lokasi induk sebagai informasi sekunder, potong bagian tengah bila perlu. Pastikan path lengkap tersedia sebelum tindakan, termasuk lewat keyboard. Pertahankan angka ukuran rata kanan.

## 2 · Overview harus menjelaskan mengapa angkanya berbeda

[Contoh visual Overview](images/overview.png) · [Cincin dan daftar](../src/ui/pages/overview.rs#L82) · [Perhitungan pilihan](../src/ui/mod.rs#L218) · [Panel disk](../src/ui/frame.rs#L50)

### P1 · Empat angka, empat pertanyaan

| Angka di contoh | Pertanyaan yang dijawab | Masalah pembacaan |
|---|---|---|
| 38.7 GB | Berapa ukuran yang terpilih di kelompok Overview? | Cincin selalu penuh selama ada pilihan, sebesar apa pun pilihannya. |
| 50.7 GB | Berapa ukuran kandidat Developer yang bisa dipilih? | Berdekatan dengan teks *17 of 24 items selected*, sehingga terbaca sebagai ukuran 17 item. |
| 26 | Berapa item yang dicentang di Overview? | Angka melekat pada aksi, sedangkan ukurannya dapat berganti saat pointer melintas. |
| 45.8 GB free | Berapa ruang kosong sekarang? | Isian batang mengukur ruang terpakai. Label dan panjang batang bergerak berlawanan. |

**Tes pikiran dari data uji** — Bila 14 MB dari 28 MB dipilih, cincin tetap penuh. Jika tinggal 1 MB, cincin juga penuh. Itu benar untuk grafik komposisi pilihan. Bentuknya mudah dibaca sebagai indikator kapasitas karena aplikasi membahas penyimpanan dan cincin yang sama juga dipakai saat proses berjalan serta setelah berhasil.

**Keputusan** — Pertahankan total pilihan di lokasi tetap. Sorot rincian kategori di barisnya sendiri. Bedakan kolom *Selected* dan *Available* atau gunakan satu ukuran utama dengan keterangan *of 50.7 GB*. Batang kapasitas diberi label *Used* beserta total. Ruang kosong tetap tertulis. Hindari menjumlahkan semua kategori bila ada folder yang tercakup dalam proyek lain.

Contoh susunan informasi dari data dokumentasi, dengan dua baris utama saja.

```text
Overview                                       45.8 GB free

38.7 GB selected  ·  26 items
Stash moves files. Space is freed only after deletion.

Category               Items selected     Selected    Available
Developer                   17 of 24       34.7 GB      50.7 GB   ›
App leftovers                0 of 14           —         8.5 GB   ›

Scan again                                      Move 26 to Stash
```

Angka Developer terpilih diambil dari contoh halaman Developer. Ini potongan rancangan, bukan hasil pengukuran build terbaru. Jika kolom tidak muat, pindahkan ukuran tersedia ke baris kedua. Cincin layak dipertahankan hanya jika membantu menemukan kategori dominan lebih cepat daripada daftar yang sudah terurut. Menebalkan cincin saja justru menambah bobot pada informasi yang ambigu.

### P1 · Status kosong terlalu percaya diri

[Cabang status Overview](../src/ui/pages/overview.rs#L131) · [Item terblokir](../src/scan.rs#L290) · [Detail](../src/ui/pages/details.rs#L19)

| Keadaan | Tampilan yang mungkin muncul | Tampilan yang disarankan |
|---|---|---|
| Hanya ada folder terblokir setelah scan | *Nothing to clean* dengan baris yang dapat dibuka | *Scan incomplete · 2 folders blocked* |
| Aman tersedia, centang dilepas manual | *review before selecting* | *0 selected · 3 safe to select* |
| Ada kandidat dan item dipakai, nol pilihan | Cabang nol pilihan mendahului jumlah yang dipakai | *0 selected · 2 in use* |
| Proyek dan folder build di dalamnya sama-sama dipilih | Ukuran Overview menghindari hitung ganda, jumlah centang tetap mencakup keduanya | *1 project · includes 1 selected build folder* |
| Beberapa berhasil dan beberapa dilewati | Cincin hijau penuh, daftar pengecualian di bawah | *8 stashed · 2 skipped* sebagai judul, disertai rincian |

Angka pada kolom saran merupakan contoh. Keadaan terblokir perlu terlihat juga ketika ada hasil lain di grup. Jangan menyimpulkan semua lokasi selesai diperiksa jika sebagian tidak terbaca.

Jumlah efektif perlu berasal dari daftar sasaran yang sama dengan eksekusi. [Eksekusi mengeluarkan anak dari pilihan](../src/state.rs#L306), sedangkan [badge menghitung ID](../src/ui/pages/overview.rs#L9). Pisahkan jumlah pilihan pengguna dari jumlah objek yang benar-benar akan dipindah bila keduanya berbeda.

### P1 · Umpan balik berubah arti tanpa perubahan pilihan

Saat pointer masuk ke grup terpilih, angka pusat berubah dari total menjadi ukuran grup. Label ikut berubah, tetapi lebih kecil. Tombol di bawahnya tetap mengacu pada seluruh pilihan Overview. Saat pengguna mengamati satu kategori, pusat visual dan pusat tindakan menyampaikan ruang lingkup berbeda.

Biarkan total tetap. Gerakkan penekanan warna atau ketebalan segmen saja. Saat aksi selesai, tampilkan *Moved to Stash* dan *Open Stash* sebagai jalan langsung menuju pemulihan. Pertahankan *Review changes* untuk riwayat. Teks *in the stash* saat ini memakai ukuran operasi terakhir, yang dapat berbeda dari total Stash lama dan baru.

## 3 · List harus membedakan apa yang dilihat dari apa yang dipilih

### P0 · Big files dapat memilih sebuah folder secara utuh

[Contoh visual Big files](images/big-files.png) · [Pemilihan wakil](../src/state.rs#L175) · [Baris bersama](../src/ui/pages/details.rs#L36)

Tes Homebrew menemukan dua file besar di dalam satu folder. Setelah pemindaian utama, satu baris folder mewakili keduanya. Saat diproses, folder itulah yang pindah. Path folder sudah ditampilkan. Kesulitannya, tampilan baris menyerupai satu file biasa dan judul halaman menjanjikan *files*. Pengguna tidak bisa mengetahui dari kolom ukuran saja apakah isi lain ikut berpindah.

**Keputusan** — Beri ikon folder disertai teks *Entire folder · contains 2 large files*. Sajikan ukuran seluruh sasaran. Bila file dan folder bercampur, tulis *2 files and 1 folder* di bagian bawah. Status seperti *Needs your review* tetap terbaca setelah judul kelompok tergulir keluar. Pertahankan penjelasan efek konkret seperti unduh ulang atau build lebih lambat.

### P1 · Developer menampilkan peringkat dan seleksi dengan tata visual serupa

[Contoh visual Developer](images/developer.png) · [Ukuran relatif](../src/ui/pages/developer.rs#L18) · [Centang kelompok](../src/ui/mod.rs#L283)

Android 15.7 GB mendapat batang penuh karena merupakan baris terbesar. Android masih terpilih sebagian. Dua elemen biru itu mengukur hal berbeda. Batang juga diberi lebar minimum 2% oleh [komponen umum](../src/ui/components.rs#L106), sehingga nilai nol perlu penanganan khusus. Pengguna dapat salah membaca baris yang hanya berisi item aktif sebagai memiliki ukuran yang tersedia.

**Keputusan** — Pertahankan urutan terbesar dahulu. Letakkan angka ukuran terpilih dekat status seleksi. Gunakan batang perbandingan netral dengan judul *Total size* atau hilangkan bila hanya mengulang urutan. Ukuran nol tidak mendapat isian. Uji tanpa logo teknologi dulu. Kolom nama sudah sangat mudah dipindai.

Kotak parsial diklik untuk melepas semua, kotak kosong memilih hanya yang aman, dan kotak kosong tanpa kandidat aman membuka rincian. Gunakan *Review ›* saat tidak ada aksi seleksi massal. Berikan kontrol fokus mandiri untuk memilih kelompok, terpisah dari membuka halaman.

### P1 · Apps menyembunyikan alasan pengecualian di balik ekspansi

[Contoh visual Apps](images/apps.png) · [Daftar dan aksi](../src/ui/pages/apps.rs#L176) · [Dialog Needs root](../src/ui/pages/root.rs#L48)

- *Select all* hanya memilih aplikasi yang tidak mempunyai peringatan. Gunakan *Select 5 without warnings* atau *Select recommended (5)*. Tampilkan alasan untuk sisanya pada baris tertutup.
- Baris yang terbuka bisa berbeda dari baris tercentang. Pada contoh, obs-studio terbuka dengan *Stash data* sedangkan tiga aplikasi lain dipilih untuk tombol bawah. Gunakan *Stash obs-studio data* untuk aksi tunggal dan *Stash 3 apps* untuk kelompok.
- Data pengguna dapat mulai dipindahkan sebelum dialog untuk folder sistem muncul. *Later* hanya menunda langkah sistem. Tulis secara eksplisit apa yang sedang diproses dan apa yang masih menunggu. Untuk sasaran khusus sistem, gunakan *Review command…* alih-alih memberi kesan bahwa Stash langsung memindahkannya.
- Ikon aplikasi asli sudah didukung ketika tersedia. Di tab Removed, ikon generik yang sama berulang di setiap baris. Pertimbangkan menghapus kolom ini saat semua ikon identik.

## 4 · Bentuk, tipografi, dan ritme

[Palet](../src/ui/theme.rs#L53) · [Komponen](../src/ui/components.rs) · [Navigasi dan warna kategori](../src/ui/navigation.rs#L18) · [Kerangka](../src/ui/frame.rs) · [Jendela](../src/ui/mod.rs#L395)

### Kontras yang perlu disentuh

Rasio dihitung dengan luminansi relatif sRGB, dibulatkan dua desimal. Angka ini untuk membandingkan pasangan warna. Tanpa inspeksi native, angka ini tidak membuktikan kepatuhan aksesibilitas.

| Pasangan warna | Rasio | Implikasi |
|---|---:|---|
| Teks sekunder gelap `#9BA1AD` pada `#141518` | 7,04∶1 | Jangan mencerahkan seluruh teks sekunder. Besaran dan posisi informasi lebih mendesak. |
| Tanda putih di Caches `#2BB8A8` | 2,46∶1 | Minus atau centang kecil bisa sulit dibedakan. |
| Tanda putih di App leftovers `#F2994A` | 2,23∶1 | Perlu warna tanda lebih gelap atau kontrol seleksi standar. |
| Putih pada tombol biru gelap `#3A6FE0` | 4,64∶1 | Warna dasar ini lebih jelas daripada beberapa warna kategori. |
| Latar fokus baris terhadap halaman gelap | 1,14∶1 | Sulit membedakan fokus keyboard dari area kosong. |
| Latar fokus baris terhadap halaman terang | 1,07∶1 | Sediakan garis fokus yang terpisah dari hover. |

**Usulan** — Pakai satu gaya checkbox multiseleksi, idealnya persegi bersudut lembut dengan tanda centang atau minus. Lingkaran warna kategori boleh dipertahankan terpisah hanya saat dipakai untuk menemukan segmen grafik. Warna kategori saat ini baru terlihat ketika ada pilihan. Memberi lima warna status tambahan akan membuat pembacaan lebih berat.

### Hierarki dan jarak yang layak diuji

- **Judul.** Pada gambar, Overview terpisah jauh dari kelompok yang dipusatkan vertikal. Judul halaman dan nama baris memiliki bobot visual berdekatan. Coba judul 17–18 px, baris utama 13–14 px, dan keterangan keputusan 12–13 px. Sisakan 11 px untuk metadata seperti waktu dan versi. Angka ini adalah titik awal prototipe.
- **Ritme.** Pertahankan dua kerapatan. Baris satu tingkat untuk log dan inventaris, dua tingkat untuk keputusan dengan konsekuensi. Di Stash, perbesar jeda antarsesi dan kecilkan jeda di dalam grup. Pemisah cukup di batas kelompok. Pada gambar Apps, ikon, checkbox, dan nama dimulai pada tiga sumbu horizontal berbeda dari isi yang diperluas. Mulai rincian di bawah nama aplikasi.
- **Pusat perhatian.** Ukuran angka 25 px di dalam cincin 180 px sudah cukup menjadi pusat perhatian. Biarkan ringkasan, daftar, dan aksi membentuk satu alur baca dengan titik awal tetap. Hindari memusatkan ulang seluruh blok ketika hasil bertambah. Beri label pada nilai yang berubah.
- **Lebar.** Ukuran awal 900 × 540, minimum 800 × 480. Pada minimum, lebar footer untuk ringkasan beserta aksi sekitar 425 px setelah sidebar 158, padding 42, jarak 10,5 dan slot versi 165. Dengan dua tombol, teks ringkasan dapat terpotong. Pertahankan tinggi konsisten 46 px. Pindahkan versi normal ke Settings dan sisakan pemberitahuan pembaruan di sidebar. Uji dulu saat ruang sempit.
- **Gerak.** Kode sudah menangani Reduce Motion. Durasi bawaan 200 ms untuk interaksi kecil, 260 ms untuk perpindahan, 600 ms untuk angka dan grafik. Jumlah pada tombol dan ukuran yang mendasari tindakan harus langsung sinkron. Hindari menampilkan nilai transisi sebagai keputusan final.
- **Fokus.** Sejumlah kontrol kelompok berada di dalam baris yang mendapat fokus sedangkan kontrolnya sendiri tidak mendapat urutan Tab eksplisit. Dialog memakai lapisan penutup, tetapi pemindahan fokus ke Cancel dan pembatasan fokus selama modal belum terlihat eksplisit. Periksa dengan keyboard sebelum menyimpulkan perilaku runtime.

## 5 · Layar penunjang dan keadaan batas

- **[History](images/history.png)** — Warna biru hash di kiri membuat ID menjadi hal pertama yang terbaca. Dorong ID ke detail, dahulukan verba dan objek. Tanda *+940 MB* untuk Restore dan *−2.1 GB* untuk Delete mengikuti perubahan pada file, bukan perubahan ruang kosong disk. Gunakan *Restored · 940 MB* dan *Deleted · 2.1 GB*. Pertahankan jejak status per file di detail. [Sumber](../src/ui/pages/history.rs#L17).
- **[Trash](../src/ui/pages/trash.rs#L19)** — Ubah judul menjadi *Finder Trash* dan tombol menjadi *Empty Trash…*. Stash milik Togok dan Trash milik Finder punya tujuan berbeda meski ikon keduanya berdekatan. Pertahankan keterangan saat ukuran belum diketahui serta jalur pemulihan saat akses ditolak.
- **[Settings](../src/ui/pages/settings.rs#L8)** — Tautan *Change size* dari Big files mengarah ke Settings dengan pembaruan di urutan pertama. Arahkan fokus ke pilihan ukuran dan sediakan jalan kembali. Samakan istilah *Ignored* dan *Exclude* jika merujuk daftar yang sama.
- **[Penggunaan pertama](../src/ui/messages.rs#L28)** — Pesan tanpa konfigurasi memberi perintah relatif `./togok.sh --init` yang bergantung pada lokasi kerja. Pengguna paket aplikasi bisa tidak memiliki skrip di direktori aktif. Tawarkan *Set up active projects…* atau petunjuk yang sesuai metode instalasi. Tampilkan ringkasan perlindungan yang masih berlaku.
- **[Hasil operasi](../src/ui/messages.rs#L43)** — Hasil Stash dari sebuah halaman item bisa muncul pada halaman item lainnya. Beri nama sumber atau nama batch agar pengguna tahu hasil itu merujuk ke tindakan sebelumnya.

## 6 · Urutan implementasi dan uji penerimaan

1. **Sasaran** — Perbaiki keadaan nol di Stash, pertahankan penanda pekerjaan lokal, tampilkan tipe file atau folder, samakan jumlah efektif dengan rencana pemindahan.
2. **Ringkasan** — Pisahkan terpilih, tersedia, terpakai, dan bebas. Perjelas hasil parsial, akses tertutup, serta apa yang masih memerlukan tinjauan.
3. **Penyajian** — Perbaiki fokus, kontras centang, hierarki path, footer sempit, dan konsistensi label. Perbarui gambar dokumentasi setelah perubahan stabil.

| Skenario uji manual | Kriteria lulus |
|---|---|
| Centang satu item Stash, lalu lepaskan | Nol sasaran. Delete dan Restore massal nonaktif. |
| Pilih satu proyek berisi pekerjaan lokal, lalu lipat grup | Risiko tetap terlihat di grup, footer atau ringkasan, dan dialog. |
| Dua folder berawalan sama dan bersufiks berbeda | Nama pembeda dapat dibaca sebelum memilih. Lokasi lengkap dapat diperiksa. |
| Arahkan pointer dari Developer ke Caches | Total untuk tombol tetap terlihat dan tidak berubah akibat hover. |
| Pilih proyek beserta build di dalamnya | Jumlah efektif dan ukuran sesuai dengan operasi setelah deduplikasi. |
| Hanya folder terblokir atau campuran terblokir dan aman | UI membedakan hasil kosong, parsial, dan belum diketahui. |
| Dua file besar di dalam satu folder | Pengguna dapat menyebutkan folder yang akan dipindahkan dan memahami bahwa seluruh isinya ikut. |
| Sebagian item dilewati, jendela minimum, pesan panjang | Jumlah berhasil dan gagal terbaca. Semua tindakan lanjutan dapat dijangkau. |
| Apps, data pengguna dan data sistem | Pengguna memahami apa yang terjadi jika memilih Later. |
| Keyboard saja, mode terang dan gelap, Reduce Motion | Fokus jelas, aksi grup dapat dijangkau, dialog menahan fokus, Escape kembali ke pemicu. |
| Buka kembali setelah Stash | Ukuran operasi terakhir dibedakan dari total Stash dan ruang kosong aktual. |

**Uji perilaku yang sudah dijalankan** — [Folder pengganti di Big files](../tests/big_files.rs#L143), [status direktori terblokir](../tests/scan.rs#L506), [penanda proyek lokal](../tests/actions.rs#L303). Ketiganya memakai data uji. Ketiganya memeriksa perilaku data, bukan hasil render.
