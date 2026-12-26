# Audit interaksi dan aksesibilitas Togok Dev

## Hasil pemeriksaan

| Area | Temuan dan perubahan | Verifikasi |
| --- | --- | --- |
| Perubahan data | Cincin dan batang bertransisi selama 600 ms. Saat tujuan berubah, transisi berlanjut dari nilai saat itu. Selama transisi, proporsi visual bisa sedikit tertinggal dari angka pilihan. | Tes perubahan arah, nilai akhir, serta kecocokan legenda dan busur. |
| Reduce Motion | Togok membaca preferensi AppKit saat jendela dibuka dan saat sinkronisasi setiap 100 ms. Saat aktif, perubahan nilai langsung selesai, halaman tidak bergeser, indikator berulang menjadi statis dan dialog langsung ditutup. | Tes unit menyimulasikan perubahan preferensi saat animasi berlangsung. Pengaturan sistem pengguna tidak diubah. |
| Fokus keyboard | Cincin fokus digambar di luar kontrol agar tata letak tetap stabil. Tombol dialog yang memudar keluar dari urutan Tab. Penutupan lewat keyboard langsung mengembalikan fokus. | Di Togok Dev, tekan Tab dua kali dari awal lalu Return untuk membuka Developer. Shift-Tab lalu Return kembali ke Overview. Perilaku dialog diperiksa lewat kode. |
| VoiceOver | Judul jendela mengikuti halaman dan bahasa antarmuka. macOS mengenali “Togok Dev — Overview” dan “Togok Dev — Developer”. Fokus aksesibilitas tetap berada pada jendela ketika fokus visual berpindah. | Pemeriksaan hierarki aksesibilitas macOS pada kedua halaman. Keluaran suara VoiceOver belum diuji. |

## Prioritas berikut untuk aksesibilitas

Kontrol GPUI di dalam jendela belum muncul sebagai elemen individual di hierarki aksesibilitas macOS. Pengguna VoiceOver belum bisa menelusuri pilihan atau memastikan target tindakan lewat label kontrol. Tooltip dan cincin fokus visual saja belum memadai.

1. Hubungkan sidebar, baris pilihan dan tombol ke API aksesibilitas macOS. Sediakan peran, nama lokal, status pilihan, ketersediaan tindakan dan notifikasi perpindahan fokus.
2. Uji dengan VoiceOver agar pengguna dapat mendengar jumlah dan ukuran pilihan, masuk ke dialog konfirmasi dengan fokus awal pada Batal, lalu kembali ke pemicu dengan Escape. Gunakan data uji tanpa menghapus file.
3. Uji perpindahan fokus melewati batas daftar panjang dan perubahan Reduce Motion dari System Settings saat pemindaian berlangsung.
