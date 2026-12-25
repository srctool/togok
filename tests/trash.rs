//! Trash dan riwayat: yang dihapus hanya yang sudah dilihat, dan Finder tidak pernah benar-benar dipanggil di sini.
mod common;
use common::*;
use std::cell::RefCell;
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::time::Duration;
use togok::history::{self, Aksi};
use togok::quarantine::pindahkan;
use togok::rules::Kategori;
use togok::state::Pusat;
use togok::trash::{Benda, Galat, Langsung, LewatFinder, Sampah};

fn benda(nama: &str) -> Benda {
    Benda { nama: nama.into(), ukuran: Some(1) }
}

fn kosongkan(s: &dyn Sampah, isi: &[Benda]) -> (Vec<String>, Vec<String>) {
    let mut hilang = Vec::new();
    let sisa = s.kosongkan(isi, &mut |b| hilang.push(b.nama.clone())).unwrap();
    (hilang, sisa.into_iter().map(|(n, s)| format!("{n}: {s}")).collect())
}

#[test]
fn hanya_yang_sudah_dilihat_yang_dihapus() {
    let r = Rumah::baru();
    let t = r.home.join(".Trash");
    let penting = tulis(r.home.join("penting/a"), "x");
    tulis(t.join(".DS_Store"), "x");
    tulis(t.join("kecil.txt"), "x");
    tulis(t.join("folder/besar"), vec![1; 2 * MB]);
    fs::set_permissions(t.join("folder"), Permissions::from_mode(0o500)).unwrap();
    symlink(penting.parent().unwrap(), t.join("tautan")).unwrap();
    let s = Langsung { folder: t.clone() };
    let isi = s.isi().unwrap();
    assert_eq!((isi.len(), isi[0].nama.as_str()), (3, "folder"));
    assert!(isi[0].ukuran.unwrap() >= 2 * MB as u64);
    tulis(t.join("datang belakangan"), "x");
    let (hilang, sisa) = kosongkan(&s, &isi);
    assert_eq!((hilang.len(), sisa.len()), (3, 0));
    assert!(t.join("datang belakangan").exists() && penting.exists());
}

#[test]
fn nama_yang_keluar_dari_trash_ditolak() {
    let r = Rumah::baru();
    let t = r.home.join(".Trash");
    let luar = tulis(r.home.join("luar"), "x");
    tulis(t.join("a/b"), "x");
    let s = Langsung { folder: t.clone() };
    let nama = ["../luar", "a/b", "..", ".", "", "/", luar.to_str().unwrap()];
    let (hilang, sisa) = kosongkan(&s, &nama.map(benda));
    assert_eq!((hilang.len(), sisa.len()), (0, nama.len()));
    assert!(luar.exists() && t.join("a/b").exists());
    // folder Trash yang ternyata tautan ke tempat lain
    symlink(r.home.join(".Trash/a"), r.home.join("palsu")).unwrap();
    assert_eq!(kosongkan(&Langsung { folder: r.home.join("palsu") }, &[benda("b")]).0.len(), 0);
    assert!(t.join("a/b").exists());
}

#[test]
fn trash_yang_belum_ada_atau_dilarang() {
    let r = Rumah::baru();
    let s = Langsung { folder: r.home.join(".Trash") };
    assert_eq!(s.isi().unwrap(), []);
    tulis(r.home.join(".Trash/a"), "x");
    fs::set_permissions(r.home.join(".Trash"), Permissions::from_mode(0o000)).unwrap();
    assert!(matches!(s.isi(), Err(Galat::Dilarang)));
    fs::set_permissions(r.home.join(".Trash"), Permissions::from_mode(0o700)).unwrap();
}

/// Finder tiruan: jawaban daftar diambil berurutan, yang terakhir diulang.
fn finder<'a, const N: usize>(daftar: [&'a str; N], dikosongkan: &'a RefCell<usize>) -> LewatFinder<impl Fn(&str) -> String + 'a> {
    let n = RefCell::new(0);
    let mut f = LewatFinder::baru(move |skrip: &str| {
        if skrip.contains("empty trash") {
            *dikosongkan.borrow_mut() += 1;
            return "\u{1f}\n".into();
        }
        let i = *n.borrow();
        *n.borrow_mut() += 1;
        format!("{}\n", daftar[i.min(N - 1)])
    });
    f.jeda = Duration::ZERO;
    f
}

#[test]
fn jawaban_finder_diurai() {
    let kali = RefCell::new(0);
    let isi = finder(["a, b\u{1e}folder\u{1e}besar\u{1f}4096\u{1e}missing value\u{1e}1,5E+10"], &kali).isi().unwrap();
    let ringkas: Vec<_> = isi.iter().map(|b| (b.nama.as_str(), b.ukuran)).collect();
    assert_eq!(ringkas, [("besar", Some(15_000_000_000)), ("a, b", Some(4096)), ("folder", None)]);
    assert_eq!(finder(["\u{1f}"], &kali).isi().unwrap(), []);
    assert!(matches!(finder(["-1743"], &kali).isi(), Err(Galat::Dilarang)));
    for (jawab, sebab) in [("-128", "cancelled in Finder"), ("", "did not answer"), ("-1728", "error -1728")] {
        let Err(Galat::Lain(s)) = finder([jawab], &kali).isi() else { panic!("{jawab}") };
        assert!(s.to_string().contains(sebab), "{s}");
    }
}

#[test]
fn finder_hanya_mengosongkan_isi_yang_sama() {
    let kali = RefCell::new(0);
    // ada yang datang setelah pengguna melihat daftarnya
    let f = finder(["a\u{1e}b\u{1f}1\u{1e}1"], &kali);
    let Err(Galat::Lain(s)) = f.kosongkan(&[benda("a")], &mut |_| panic!("tidak boleh ada yang terhapus")) else { panic!() };
    assert!(s.to_string().contains("has changed") && *kali.borrow() == 0);
    // Finder menjawab sebelum selesai: ditunggu sampai kosong
    let dua = "a\u{1e}a\u{1f}1\u{1e}1";
    let f = finder([dua, dua, "a\u{1f}1", "\u{1f}"], &kali);
    assert_eq!(kosongkan(&f, &[benda("a"), benda("a")]), (vec!["a".to_string(), "a".into()], vec![]));
    // yang ditinggal Finder disebut
    let f = finder(["a\u{1e}b\u{1f}1\u{1e}1", "b\u{1f}1"], &kali);
    assert_eq!(kosongkan(&f, &[benda("a"), benda("b")]), (vec!["a".to_string()], vec!["b: Finder left it in the Trash".into()]));
    assert_eq!(*kali.borrow(), 2);
}

#[test]
fn mengosongkan_trash_tercatat_di_riwayat() {
    let r = Rumah::baru();
    tulis(r.home.join(".Trash/a"), "x");
    tulis(r.home.join(".Trash/b/c"), "x");
    let p = Pusat::baru(r.cfg());
    p.muat_sampah();
    tunggu(&p);
    let isi = p.lihat().sampah.clone().unwrap().unwrap();
    p.kosongkan_sampah(isi);
    tunggu(&p);
    let k = p.lihat();
    assert_eq!((k.hasil.as_ref().unwrap().1.jumlah, k.sampah.as_ref().unwrap().as_ref().unwrap().len()), (2, 0));
    assert_eq!((k.riwayat[0].aksi, k.riwayat[0].aksi.tanda(), k.riwayat[0].judul()), (Aksi::Empty, "-", "Empty Trash: 2 items".to_string()));
}

#[test]
fn mengosongkan_riwayat_tidak_menyentuh_stash() {
    let r = Rumah::baru();
    let nm = r.proyek("lama").join("node_modules");
    let c = r.cfg();
    pindahkan(&[item(&nm, Kategori::Dev)], &c).unwrap();
    let p = Pusat::baru(r.cfg());
    let jumlah = || {
        let k = p.lihat();
        (k.riwayat.len(), k.karantina.len())
    };
    assert_eq!(jumlah(), (1, 1));
    p.hapus_riwayat();
    tunggu(&p);
    assert_eq!(jumlah(), (0, 1));
    assert_eq!(p.lihat().hasil.as_ref().unwrap().1.jumlah, 1);
    history::kosongkan(&c).unwrap(); // sudah kosong bukan kesalahan
    let simpanan = p.lihat().karantina[0].isi.karantina.clone();
    p.pulihkan(vec![simpanan]);
    tunggu(&p);
    assert!(nm.exists());
    assert_eq!(jumlah(), (1, 0));
}
