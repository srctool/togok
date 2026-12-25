//! Big files: hanya file milik pengguna yang bisa dipindah; data aplikasi dan proyek terlindung hanya dilihat.
mod common;
use common::*;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use togok::big_files::cari;
use togok::quarantine::pindahkan;
use togok::rules::{Config, Kategori, Level};
use togok::safety::alasan_tolak;
use togok::state::Pusat;

/// File 51 MB. Salinannya klon APFS, jadi tidak memakan ruang.
fn besar(r: &Rumah, p: &str) -> PathBuf {
    let (asal, p) = (r.home.parent().unwrap().join("asal"), r.home.join(p));
    if !asal.exists() {
        tulis(&asal, vec![1; 51 * MB]);
    }
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::copy(asal, &p).unwrap();
    p
}

fn cfg_kecil(r: &Rumah) -> Config {
    let c = r.cfg();
    c.setelan.atur_min_besar(50).unwrap();
    c
}

#[test]
fn yang_ditampilkan_dan_yang_bisa_dipilih() {
    let r = Rumah::baru();
    let (lama, _) = (r.proyek("lama"), r.proyek("github/kerja/api"));
    let bisa = [("Downloads/film.MOV", "Video"), ("Desktop/a b.zip", "Archive"), ("Development/lama/data.sql", "Database or dump"), ("tanpa-akhiran", "File")];
    let paket = [("Parallels/Windows.pvm", "Virtual machine"), ("Development/lama/simbol/WebRTC.framework.dSYM", "Debug symbols")];
    let lihat = [("Library/Containers/x/Docker.raw", "app data"), (".ollama/blob", "app data"), ("Development/github/kerja/api/a.zip", "protected project"), ("Development/lama/terlacak.bin", "tracked by git")];
    let tidak = ["Development/lama/node_modules/x.bin", ".Trash/a.dmg", ".togok/stash/1/a", ".togok-dev/stash/1/b", "Pictures/Foto.photoslibrary/originals/a.mov", "Development/lama/.git/objects/pack/x.pack", "lewati/a.mov"];
    bisa.iter().chain(&lihat).map(|x| x.0).chain(tidak).chain(["simpan.mov"]).for_each(|p| _ = besar(&r, p));
    paket.iter().for_each(|p| _ = besar(&r, &format!("{}/isi/disk", p.0)));
    git(&lama, &["add", "-f", "terlacak.bin"]);
    symlink(r.home.join("simpan.mov"), r.home.join("tautan.mov")).unwrap();
    fs::File::create(r.home.join("renggang.img")).unwrap().set_len(1 << 40).unwrap(); // tidak memakai disk
    tulis(r.home.join("kecil.mov"), vec![1; MB]);
    let c = cfg_kecil(&r);
    c.kecuali.tambah(&r.home.join("lewati")).unwrap();
    c.kecuali.tambah(&r.home.join("simpan.mov")).unwrap();
    let temu = cari(&c);
    let ambil = |p: &str| temu.iter().find(|i| i.path == r.home.join(p)).unwrap_or_else(|| panic!("{p} tidak ketemu"));
    for (p, jenis) in bisa.into_iter().chain(paket) {
        assert_eq!((ambil(p).level, ambil(p).alasan.to_string().as_str()), (Level::Tinjau, jenis), "{p}");
        assert!(ambil(p).ukuran >= 51 * MB as u64);
    }
    for (p, sebab) in lihat {
        assert!(ambil(p).level == Level::Catatan && ambil(p).alasan.to_string().contains(sebab), "{p}: {}", ambil(p).alasan);
    }
    assert!(ambil("simpan.mov").diabaikan);
    assert_eq!(temu.len(), bisa.len() + paket.len() + lihat.len() + 1, "{:?}", temu.iter().map(|i| &i.path).collect::<Vec<_>>());
}

#[test]
fn pengaman_menilai_ulang_sebelum_dipindah() {
    let r = Rumah::baru();
    r.proyek("github/kerja/api");
    let c = r.cfg();
    let tolak = |p: &Path| alasan_tolak(&item_level(p, Kategori::Besar, Level::Tinjau), &c).map(|s| s.to_string());
    for p in ["Library/Application Support/a/b", ".ssh/id", "library/x", "Applications/A.app/x", "Development/github/kerja/api/a.zip", "Pictures/Foto.photoslibrary/a/b.mov", "Development/x/.git/pack", "Parallels/Windows.pvm/a/disk.hds"] {
        let f = tulis(r.home.join(p), "x");
        assert!(tolak(&f).is_some() && f.exists(), "{p} lolos");
    }
    // folder utuh, folder pribadi, dan tautan bukan file besar
    tulis(r.home.join("Downloads/isi/a"), "x");
    symlink(r.home.join("Downloads/isi/a"), r.home.join("tautan")).unwrap();
    for p in ["Downloads", "Downloads/isi", "tautan", ""] {
        assert!(tolak(&r.home.join(p)).is_some(), "{p} lolos");
    }
    let terbuka = tulis(r.home.join("Downloads/terbuka.log"), "x");
    let _tail = Anak::baru(Command::new("/usr/bin/tail").arg("-f").arg(&terbuka).current_dir("/"));
    togok::running::potret_baru();
    assert!(tolak(&terbuka).unwrap().contains("a process is working"));
    assert_eq!(tolak(&r.home.join("Downloads/isi/a")), None);
    assert_eq!(tolak(&r.home.join("Parallels/Windows.pvm")), None);
}

#[test]
fn dipindah_lalu_dikembalikan() {
    let r = Rumah::baru();
    let f = besar(&r, "Downloads/film.mov");
    let c = cfg_kecil(&r);
    let h = pindahkan(&cari(&c), &c).unwrap();
    assert_eq!((h.pindah.len(), h.pindah[0].jenis.as_str(), f.exists()), (1, "Big file", false));
    pulihkan(&h.sesi.unwrap(), None, &c).unwrap();
    assert!(f.exists());
}

#[test]
fn batas_tersimpan_dan_file_rusak_dilaporkan() {
    let r = Rumah::baru();
    assert_eq!(r.cfg().setelan.min_besar_mb(), 1024);
    r.cfg().setelan.atur_min_besar(250).unwrap();
    assert_eq!(r.cfg().setelan.min_besar_mb(), 250);
    r.cfg().setelan.atur_min_besar(0).unwrap();
    assert_eq!(r.cfg().setelan.min_besar_mb(), 50);
    tulis(r.home.join(togok::channel::DATA_DIR).join("settings.json"), "{}");
    assert_eq!(r.cfg().setelan.min_besar_mb(), 1024);
    tulis(r.home.join(togok::channel::DATA_DIR).join("settings.json"), "{rusak");
    assert!(Config::muat_dari(&r.home).err().unwrap().contains("settings.json"));
}

#[test]
fn hasilnya_mengikuti_pengaturan_dan_daftar_exclude() {
    let r = Rumah::baru();
    let f = besar(&r, "Downloads/film.mov");
    let p = Pusat::baru(r.cfg());
    let keadaan = || p.lihat().items.values().find(|i| i.path == f).map(|i| (i.level, i.diabaikan));
    p.atur_min_besar(100).unwrap(); // halamannya belum pernah dibuka, jadi belum mencari
    assert_eq!(p.lihat().besar, togok::state::Pencarian::Belum);
    p.cari_besar();
    tunggu(&p);
    assert_eq!(keadaan(), None);
    p.atur_min_besar(50).unwrap();
    p.cari_besar(); // selagi mencari: diulang, bukan dobel
    tunggu(&p);
    assert_eq!((keadaan(), p.lihat().items.len()), (Some((Level::Tinjau, false)), 1));
    p.pindai(); // pemindaian biasa tidak menghapus hasilnya
    tunggu(&p);
    assert_eq!(keadaan(), Some((Level::Tinjau, false)));
    // Exclude lalu Undo langsung, tanpa mencari ulang
    assert!(p.kecualikan(&[f.clone()]).is_empty());
    assert_eq!(keadaan(), Some((Level::Catatan, true)));
    p.batal_kecuali(&[f.clone()]).unwrap();
    assert_eq!((keadaan(), p.lihat().besar), (Some((Level::Tinjau, false)), togok::state::Pencarian::Selesai));
    // sudah dikecualikan saat mencari: Include mencari ulang sendiri
    p.kecualikan(&[f.clone()]);
    p.cari_besar();
    tunggu(&p);
    p.batal_kecuali(&[f.clone()]).unwrap();
    tunggu(&p);
    assert_eq!(keadaan(), Some((Level::Tinjau, false)));
}

#[test]
fn file_di_dalam_folder_yang_bisa_dipilih_diwakili_foldernya() {
    let r = Rumah::baru();
    let foto = besar(&r, "Downloads/film.mov");
    besar(&r, "Library/Caches/Homebrew/downloads/a.bin"); // aturannya tidak menunggu program apa pun, jadi tidak bergantung pada Mac ini
    besar(&r, "Library/Caches/Homebrew/downloads/b.bin");
    let lepas = besar(&r, "Library/Application Support/Kopi/data.bin");
    let p = Pusat::baru(cfg_kecil(&r));
    p.cari_besar();
    tunggu(&p);
    assert_eq!(p.lihat().tampil_besar().len(), 4); // belum dipindai: filenya sendiri
    p.pindai();
    tunggu(&p);
    let tampil = || -> Vec<(PathBuf, bool)> {
        let k = p.lihat();
        let mut v: Vec<_> = k.tampil_besar().iter().map(|id| &k.items[id]).map(|i| (i.path.clone(), i.level != Level::Catatan)).collect();
        v.sort();
        v
    };
    let cache = r.home.join("Library/Caches/Homebrew");
    assert_eq!(tampil(), [(foto.clone(), true), (lepas.clone(), false), (cache.clone(), true)]);
    // foldernya dipindah dari Big files seperti dari halaman asalnya
    let id = p.lihat().items.iter().find(|(_, i)| i.path == cache).map(|x| *x.0).unwrap();
    p.bersihkan(vec![id]);
    tunggu(&p);
    assert!(!cache.exists());
    assert_eq!(p.lihat().karantina.len(), 1);
}
