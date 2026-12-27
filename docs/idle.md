# Togok Dev saat idle

Jalankan dari root repo pada macOS dengan SDK yang menyediakan `rusage_info_v6`.

```sh
cargo build --locked
python3 scripts/measure-idle.py
```

Skrip membuka dua proses GUI Dev secara bergantian dengan HOME sementara yang berbeda.
Setiap proses menyelesaikan scan awal lalu menunggu lima detik. Pengukuran selama 65 detik
mencakup satu interval pemeriksaan kapasitas. Pada kondisi kedua, menu bar aktif
dan ambang peringatan diatur ke 10 GB. Jendela dibiarkan terbuka tanpa interaksi.

Skrip membaca `proc_pid_rusage` untuk PID proses utama saja. CPU adalah selisih waktu
user dan sistem dibagi durasi, dengan satu inti setara 100%. Memori memakai
`ri_phys_footprint` pada awal dan akhir, energi memakai selisih `ri_energy_nj`.
Angka ini tidak mencakup seluruh sistem, layar, atau proses pendamping seperti `ps`.
Pengukuran tunggal pada build debug tidak cukup untuk menyimpulkan pengaruh fitur
terhadap baterai atau kinerja build rilis.

## Hasil lokal pada Apple Silicon

| Menu bar dan peringatan | Durasi | CPU | Memori awal | Memori akhir | Energi proses |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nonaktif | 65,35 dtk | 0,191% | 77,30 MiB | 76,77 MiB | 41,799 mJ |
| Aktif | 65,04 dtk | 0,325% | 80,45 MiB | 81,92 MiB | 59,778 mJ |

Isi `measurements.json` tidak berubah pada kedua pengukuran. Tes
`capacity_checks_are_opt_in_and_do_not_schedule_scans` memeriksa bahwa pengecekan
kapasitas memperbarui angka disk tanpa menambah scan dan berhenti saat dinonaktifkan.
