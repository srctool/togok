//! Daftar Exclude: tidak dipindai, tidak dipindah, dan tidak pernah gagal diam-diam.
mod common;
use common::*;
use togok::quarantine::pindahkan;
use togok::rules::{Config, Kategori, Level};
use togok::safety::alasan_tolak;
use togok::scan::{Item, pindai_semua};
use togok::state::Pusat;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

fn pindai(c: &Config, k: Kategori) -> Vec<Item> {
    pindai_semua(c, &[k], 0, &|_| {})
}

fn cari(items: &[Item], p: &PathBuf) -> Option<(Level, bool)> {
    items.iter().find(|i| i.path == *p).map(|i| (i.level, i.diabaikan))
}

#[test]
fn daftar_tersimpan_dan_catatan_di_file_dibiarkan() {
    let r = Rumah::baru();
    let file = tulis(r.home.join(togok::channel::DATA_DIR).join("exclude"), "# punyaku\n~/satu");
    let c = r.cfg();
    c.kecuali.tambah(&r.home.join("dua tiga")).unwrap();
    c.kecuali.tambah(&PathBuf::from("/Volumes/luar")).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "# punyaku\n~/satu\n~/dua tiga\n/Volumes/luar\n");
    assert_eq!(r.cfg().kecuali.daftar(), [r.home.join("satu"), r.home.join("dua tiga"), "/Volumes/luar".into()]);
    c.kecuali.hapus(&r.home.join("satu")).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "# punyaku\n~/dua tiga\n/Volumes/luar\n");
    for (p, sebab) in [(r.home.join("dua tiga"), "already on the list"), (r.home.clone(), "nothing would be left"), ("/".into(), "nothing would be left"),
        ("relatif".into(), "not supported"), (r.home.join("a\nb"), "not supported"), (r.home.join("a/../b"), "not supported")] {
        let s = c.kecuali.tambah(&p).unwrap_err().to_string();
        assert!(s.contains(sebab), "{s}");
    }
    assert_eq!(c.kecuali.daftar().len(), 2);
}

#[test]
fn file_rusak_menghentikan_togok_bukan_dianggap_kosong() {
    let r = Rumah::baru();
    let c = r.cfg();
    let nm = r.proyek("lama").join("node_modules");
    tulis(r.home.join(togok::channel::DATA_DIR).join("exclude"), "tanpa/garis/miring\n");
    assert!(Config::muat_dari(&r.home).is_err());
    assert!(pindahkan(&[item(&nm, Kategori::Dev)], &c).is_err() && nm.exists());
    tulis(r.home.join(togok::channel::DATA_DIR).join("exclude"), [0xff, 0xfe]);
    assert!(Config::muat_dari(&r.home).is_err());
}

#[test]
fn folder_yang_dikecualikan_tidak_dipindai() {
    let r = Rumah::baru();
    let (a, b, c2) = (r.proyek("lama"), r.proyek("lama2"), r.proyek("lain"));
    let aktif = r.proyek("github/kerja/api").join("node_modules");
    let cache = tulis(r.home.join(".cache/uv/x"), "x").parent().unwrap().to_path_buf();
    tulis(r.home.join(".cache/pnpm/x"), "x");
    let c = r.cfg();
    for p in [&a, &c2.join("node_modules"), &aktif, &cache] {
        c.kecuali.tambah(p).unwrap();
    }
    let dev = pindai(&c, Kategori::Dev);
    assert_eq!(cari(&dev, &a.join("node_modules")), None);
    assert_eq!(cari(&dev, &b.join("node_modules")), Some((Level::Aman, false))); // awalan namanya sama, tetapi folder lain
    assert_eq!(cari(&dev, &c2.join("node_modules")), Some((Level::Catatan, true)));
    assert_eq!(cari(&pindai(&c, Kategori::Active), &aktif), Some((Level::Catatan, true)));
    let i = pindai(&c, Kategori::Cache).into_iter().find(|i| i.path == cache).unwrap();
    assert_eq!((i.level, i.ukuran, i.alasan.to_string()), (Level::Catatan, 0, "ignored, on your Exclude list".into()));
}

#[test]
fn induk_isi_dan_jalan_lain_ke_folder_itu_ditolak() {
    let r = Rumah::baru();
    let (p, lain) = (r.proyek("lama"), r.proyek("lain"));
    let nm = p.join("node_modules");
    let c = r.cfg();
    assert_eq!(alasan_tolak(&item(&nm, Kategori::Dev), &c), None);
    // dipilih lewat tautan dan dengan huruf besar yang berbeda
    symlink(&p, r.home.join("tautan")).unwrap();
    for x in [r.home.join("tautan"), r.home.join("tautan/node_modules/a"), r.dev.join("LAMA/node_modules")] {
        c.kecuali.tambah(&x).unwrap();
        let s = alasan_tolak(&item(&nm, Kategori::Dev), &c).unwrap_or_else(|| panic!("{} lolos", x.display())).to_string();
        assert!(s.contains("ignored"), "{s}");
        c.kecuali.hapus(&x).unwrap();
    }
    c.kecuali.tambah(&nm).unwrap();
    let s = alasan_tolak(&item_level(&p, Kategori::Project, Level::Tinjau), &c).unwrap().to_string();
    assert_eq!(s, "contains an ignored folder: ~/Development/lama/node_modules");
    // yang ditambahkan dari jendela lain tetap berlaku saat memindah
    let lama = r.cfg();
    c.kecuali.tambah(&lain).unwrap();
    let h = pindahkan(&[item(lain.join("node_modules"), Kategori::Dev)], &lama).unwrap();
    assert!(h.pindah.is_empty() && h.dilewati[0].1.to_string().contains("ignored") && lain.join("node_modules").exists());
}

#[test]
fn hasil_pindai_langsung_ditandai() {
    let r = Rumah::baru();
    let nm = r.proyek("lama").join("node_modules");
    let lain = r.proyek("lain").join("node_modules");
    tulis(nm.join("besar"), vec![1; 21 * MB]);
    tulis(lain.join("besar"), vec![1; 21 * MB]);
    let p = Pusat::baru(r.cfg());
    p.pindai();
    tunggu(&p);
    let level = |x: &PathBuf| p.lihat().items.values().find(|i| i.path == *x).map(|i| (i.level, i.diabaikan));
    assert_eq!((level(&nm), level(&lain)), (Some((Level::Aman, false)), Some((Level::Aman, false))));
    assert!(p.kecualikan(&[r.dev.join("lama")]).is_empty());
    assert_eq!((level(&nm), level(&lain)), (Some((Level::Catatan, true)), Some((Level::Aman, false))));
    let ids = p.lihat().items.keys().copied().collect();
    p.bersihkan(ids);
    tunggu(&p);
    assert!(nm.exists() && !lain.exists());
    assert!(!p.lihat().perlu_pindai);
    // sudah diukur sebelum ditandai: langsung kembali seperti semula, tanpa memindai ulang
    p.batal_kecuali(&[r.dev.join("lama")]).unwrap();
    assert_eq!((level(&nm), p.lihat().perlu_pindai), (Some((Level::Aman, false)), false));
    assert!(p.lihat().items.values().any(|i| i.path == nm && i.ukuran >= 21 * MB as u64));
    // sudah dikecualikan saat memindai: belum pernah diukur
    assert!(p.kecualikan(&[nm.clone()]).is_empty());
    p.pindai();
    tunggu(&p);
    assert_eq!(level(&nm), Some((Level::Catatan, true)));
    p.batal_kecuali(&[nm.clone()]).unwrap();
    assert!(p.lihat().perlu_pindai && level(&nm).is_none());
    p.pindai();
    tunggu(&p);
    assert_eq!((level(&nm), p.lihat().perlu_pindai), (Some((Level::Aman, false)), false));
}

#[test]
fn dikecualikan_bertumpuk_baru_kembali_setelah_semuanya_dicabut() {
    let r = Rumah::baru();
    let nm = r.proyek("lama").join("node_modules");
    tulis(nm.join("besar"), vec![1; 21 * MB]);
    let p = Pusat::baru(r.cfg());
    p.pindai();
    tunggu(&p);
    let level = || p.lihat().items.values().find(|i| i.path == nm).map(|i| (i.level, i.diabaikan));
    let induk = r.dev.join("lama");
    // satu yang gagal tidak membatalkan yang lain
    let gagal = p.kecualikan(&[nm.clone(), r.home.clone(), induk.clone()]);
    assert!(gagal.len() == 1 && gagal[0].to_string().contains("nothing would be left"));
    p.batal_kecuali(&[nm.clone()]).unwrap();
    assert_eq!((level(), p.lihat().perlu_pindai), (Some((Level::Catatan, true)), false));
    p.batal_kecuali(&[induk]).unwrap();
    assert_eq!((level(), p.lihat().perlu_pindai), (Some((Level::Aman, false)), false));
}
