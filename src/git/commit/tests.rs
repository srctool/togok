use super::*;

fn jalan(p: &Path, args: &[&str]) -> String {
    let out = git(p, args).unwrap();
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn siapkan(p: &Path) {
    fs::create_dir_all(p).unwrap();
    jalan(p, ["init", "-q", "-b", "main"].as_slice());
    for (k, v) in
        [("user.name", "Tester"), ("user.email", "tester@example.org"), ("commit.gpgSign", "false"), ("core.hooksPath", "/dev/null")]
    {
        jalan(p, &["config", k, v]);
    }
}

fn repo() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().canonicalize().unwrap().join("Tim Saya");
    siapkan(&p);
    fs::write(p.join("a"), "awal").unwrap();
    jalan(&p, &["add", "a"]);
    jalan(&p, &["commit", "-m", "awal"]);
    (t, p)
}

fn pasang(p: &Path) -> PathBuf {
    let remote = p.parent().unwrap().join("remote.git");
    fs::create_dir(&remote).unwrap();
    jalan(&remote, &["init", "--bare", "-b", "main"]);
    jalan(p, &["remote", "add", "origin", remote.to_str().unwrap()]);
    remote
}

fn tugas_buat(_r: &Tinjauan, pilih: &[bool]) -> Tugas {
    Tugas::Buat(pilih.to_vec(), "Pesan 'lokal' $(contoh)".into())
}

fn jalankan_semua(p: &Path, cara: Cara) -> Result<Hasil, Teks> {
    let r = tinjau(p, cara)?;
    jalankan(&r, tugas_buat(&r, &vec![true; r.files.len()]))
}

#[test]
fn commit_staged_parsial_dan_file_baru_tetap_utuh() {
    let (_t, p) = repo();
    fs::write(p.join("a"), "staged").unwrap();
    jalan(&p, &["add", "a"]);
    fs::write(p.join("a"), "belum").unwrap();
    fs::write(p.join("baru"), "baru").unwrap();
    let r = tinjau(&p, Cara::Commit).unwrap();
    assert!(r.staged && r.files.len() == 1 && r.files[0].path == "a");
    assert!(jalankan(&r, Tugas::Buat(vec![true], "  ".into())).is_err());
    jalankan(&r, Tugas::Buat(vec![true], "Jaga sebagian".into())).unwrap();
    assert_eq!(jalan(&p, &["show", "HEAD:a"]), "staged");
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "belum");
    assert_eq!(jalan(&p, &["status", "--porcelain"]), "M a\n?? baru");
}

#[test]
fn perubahan_setelah_ditinjau_ditolak_dan_path_literal() {
    let (_t, p) = repo();
    fs::write(p.join("a"), "edit").unwrap();
    fs::write(p.join("pilih*"), "satu").unwrap();
    fs::write(p.join("pilih dua"), "dua").unwrap();
    let r = tinjau(&p, Cara::Commit).unwrap();
    fs::write(p.join("a"), "berubah lagi").unwrap();
    assert!(jalankan(&r, Tugas::Buat(vec![true, true, true], "gagal".into())).is_err());
    assert_eq!(jalan(&p, &["log", "-1", "--format=%s"]), "awal");
    let r = tinjau(&p, Cara::Commit).unwrap();
    let pilih: Vec<_> = r.files.iter().map(|f| f.path == "pilih*").collect();
    jalankan(&r, tugas_buat(&r, &pilih)).unwrap();
    assert_eq!(jalan(&p, &["diff", "HEAD^", "HEAD", "--name-only"]), "pilih*");
    assert_eq!(jalan(&p, &["status", "--porcelain"]), "M a\n?? \"pilih dua\"");
}

#[test]
fn tanpa_remote_commit_tetap_ada() {
    for cara in [Cara::Push, Cara::Sync] {
        let (_t, p) = repo();
        fs::write(p.join("a"), "lokal").unwrap();
        let e = jalankan_semua(&p, cara).unwrap_err().to_string();
        assert!(e.contains("Local commit") && e.contains("origin"), "{e}");
        assert_eq!(jalan(&p, &["show", "HEAD:a"]), "lokal");
    }
}

#[test]
fn push_dan_sync_ke_cabang_baru() {
    for cara in [Cara::Push, Cara::Sync] {
        let (_t, p) = repo();
        let remote = pasang(&p);
        fs::write(p.join("a"), "lokal").unwrap();
        jalankan_semua(&p, cara).unwrap();
        assert_eq!(head(&p), head(&remote));
        assert_eq!(jalan(&remote, &["log", "-1", "--format=%s"]), "Pesan 'lokal' $(contoh)");
    }
}

#[test]
fn remote_lebih_baru_push_ditolak_atau_sync_merge_dulu() {
    for cara in [Cara::Push, Cara::Sync] {
        let (_t, p) = repo();
        let remote = pasang(&p);
        jalan(&p, &["push", "-u", "origin", "main"]);
        let lain = p.parent().unwrap().join("lain");
        siapkan(&lain);
        jalan(&lain, &["remote", "add", "origin", remote.to_str().unwrap()]);
        jalan(&lain, &["pull", "origin", "main"]);
        fs::write(lain.join("b"), "remote").unwrap();
        jalankan_semua(&lain, Cara::Push).unwrap();
        let lama = head(&remote);
        fs::write(p.join("a"), "lokal").unwrap();
        if cara == Cara::Sync {
            jalankan_semua(&p, cara).unwrap();
            assert_eq!(head(&p), head(&remote));
            assert_eq!(fs::read_to_string(p.join("b")).unwrap(), "remote");
            assert_eq!(jalan(&p, &["show", "HEAD:a"]), "lokal");
        } else {
            let e = jalankan_semua(&p, cara).unwrap_err().to_string();
            assert!(e.contains("Local commit"), "{e}");
            assert_eq!(head(&remote), lama);
            assert_eq!(jalan(&p, &["show", "HEAD:a"]), "lokal");
        }
    }
}

#[test]
fn perubahan_tujuan_dan_indeks_membatalkan_commit() {
    let (_t, p) = repo();
    let remote = pasang(&p);
    fs::write(p.join("a"), "isi baru").unwrap();
    jalan(&p, &["add", "a"]);
    let preview = tinjau(&p, Cara::Push).unwrap();
    jalan(&p, &["remote", "set-url", "origin", "/tidak/dipakai"]);
    assert!(jalankan(&preview, Tugas::Buat(vec![true], "tujuan berubah".into())).is_err());
    jalan(&p, &["remote", "set-url", "origin", remote.to_str().unwrap()]);
    fs::write(p.join("a"), "isi lain").unwrap();
    jalan(&p, &["add", "a"]);
    assert!(jalankan(&preview, Tugas::Buat(vec![true], "indeks berubah".into())).is_err());
    assert_eq!(jalan(&p, &["show", ":a"]), "isi lain");
    assert_eq!(jalan(&p, &["show", "HEAD:a"]), "awal");
    assert!(head(&remote).is_none());
}

#[test]
fn commit_pertama_dan_cabang_tujuan_berbeda() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().canonicalize().unwrap().join("baru");
    siapkan(&p);
    let remote = pasang(&p);
    jalan(&p, &["config", "branch.main.remote", "origin"]);
    jalan(&p, &["config", "branch.main.merge", "refs/heads/tim/api"]);
    fs::write(p.join("pertama.txt"), "pertama").unwrap();
    jalankan_semua(&p, Cara::Sync).unwrap();
    assert_eq!(jalan(&remote, &["rev-parse", "refs/heads/tim/api"]), head(&p).unwrap());
    assert!(head(&remote).is_none());
}

#[test]
fn sync_tidak_mengganti_pekerjaan_yang_belum_di_commit() {
    let (_t, p) = repo();
    let remote = pasang(&p);
    jalan(&p, &["push", "-u", "origin", "main"]);
    let lama = head(&remote);
    fs::write(p.join("a"), "staged").unwrap();
    jalan(&p, &["add", "a"]);
    fs::write(p.join("a"), "tetap lokal").unwrap();
    let hasil = jalankan_semua(&p, Cara::Sync).unwrap_err().to_string();
    assert!(hasil.contains("Tracked changes"), "{hasil}");
    assert_eq!(head(&remote), lama);
    assert_eq!(jalan(&p, &["show", "HEAD:a"]), "staged");
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "tetap lokal");
}

#[test]
fn konflik_keep_mine_lalu_lanjut_dan_push() {
    let (_t, p, lain) = repo_dengan_remote();
    let remote = p.parent().unwrap().join("remote.git");
    let (r, k, lokal) = konflik(&p, &lain, "lokal", "remote");
    assert_eq!([k.files[0].path.as_str()], ["a"]);
    assert!(!k.siap());
    // Commit lokal tetap ada, remote belum berubah sebelum push.
    assert_eq!(head(&p).as_deref(), Some(lokal.as_str()));
    assert_eq!(head(&remote), Some(jalan(&lain, &["rev-parse", "HEAD"])));
    // Continue & Push ditolak sebelum semua file punya pilihan.
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Lanjut)).unwrap() else { panic!("harus tetap konflik") };
    let e = k.galat.as_ref().unwrap().to_string();
    assert!(e.contains("Resolve every conflict"), "{e}");
    assert!(!k.siap());
    // Keep Mine memakai versi lokal.
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Lokal))).unwrap() else { panic!("harus tetap konflik") };
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "lokal");
    assert!(k.siap() && k.galat.is_none());
    // File yang diedit setelah dipilih menahan Continue & Push dan melepas pilihannya.
    fs::write(p.join("a"), "diubah lagi").unwrap();
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Lanjut)).unwrap() else { panic!("harus tetap konflik") };
    let e = k.galat.as_ref().unwrap().to_string();
    assert!(e.contains("A resolved file changed"), "{e}");
    assert!(!k.siap());
    // Perbaiki lewat editor lalu Use Edited File.
    fs::write(p.join("a"), "lokal disunting").unwrap();
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Edit))).unwrap() else { panic!("harus tetap konflik") };
    assert!(k.siap());
    let Hasil::Selesai(x) = jalankan(&r, Tugas::Atasi(k, Aksi::Lanjut)).unwrap() else { panic!("harus selesai") };
    assert!(x.to_string().contains("pushed to origin/main"), "{}", x);
    // Push berisi merge commit dengan dua induk dan remote ikut maju.
    assert_eq!(head(&p), head(&remote));
    let induk_s = jalan(&p, &["log", "-1", "--format=%P"]);
    let induk: Vec<&str> = induk_s.split(' ').collect();
    assert_eq!(induk, [lokal.as_str(), jalan(&lain, &["rev-parse", "HEAD"]).as_str()]);
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "lokal disunting");
    assert!(jalan(&p, &["status", "--porcelain"]).is_empty());
}

#[test]
fn konflik_pakai_remote_dan_yang_dihapus_remote() {
    let (_t, p, lain) = repo_dengan_remote();
    let (r, k, _) = konflik(&p, &lain, "lokal", "remote");
    // Use Remote memakai versi remote.
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Remote))).unwrap() else { panic!("harus tetap konflik") };
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "remote");
    let Hasil::Selesai(_) = jalankan(&r, Tugas::Atasi(k, Aksi::Lanjut)).unwrap() else { panic!("harus selesai") };
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "remote");

    // Remote menghapus a, lokal mengubahnya: Use Remote ikut menghapus.
    let (_t2, p2, lain2) = repo_dengan_remote();
    let (r, k) = konflik_hapus_remote(&p2, &lain2);
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Remote))).unwrap() else { panic!("harus tetap konflik") };
    assert!(!p2.join("a").exists());
    assert!(k.siap());
    let Hasil::Selesai(_) = jalankan(&r, Tugas::Atasi(k, Aksi::Lanjut)).unwrap() else { panic!("harus selesai") };
    assert!(!git(&p2, &["cat-file", "-e", "HEAD:a"]).unwrap().status.success());
}

#[test]
fn konflik_dihapus_lokal_keep_mine_tetap_menghapus() {
    let (_t, p, lain) = repo_dengan_remote();
    fs::remove_file(p.join("a")).unwrap();
    fs::write(p.join("x"), "tambahan").unwrap();
    fs::write(lain.join("a"), "remote").unwrap();
    jalan(&lain, &["commit", "-am", "remote"]);
    jalan(&lain, &["push", "origin", "main"]);
    let r = tinjau(&p, Cara::Sync).unwrap();
    assert_eq!(r.files.iter().map(|f| (f.path.as_str(), f.status)).collect::<Vec<_>>(), [("a", 'D'), ("x", '?')]);
    let Hasil::Konflik(k) = jalankan(&r, tugas_buat(&r, &[true, true])).unwrap() else { panic!("harus konflik") };
    assert_eq!(k.files.len(), 1);
    assert!(!k.files[0].lokal && k.files[0].remote);
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Lokal))).unwrap() else { panic!("harus tetap konflik") };
    assert!(!p.join("a").exists() && k.siap());
    let Hasil::Selesai(_) = jalankan(&r, Tugas::Atasi(k, Aksi::Lanjut)).unwrap() else { panic!("harus selesai") };
    assert!(!git(&p, &["cat-file", "-e", "HEAD:a"]).unwrap().status.success());
    assert_eq!(jalan(&p, &["show", "HEAD:x"]), "tambahan");
}

#[test]
fn konflik_penanda_menahan_lanjut_sampai_dibersihkan() {
    let (_t, p, lain) = repo_dengan_remote();
    let (r, k, _) = konflik(&p, &lain, "lokal", "remote");
    // File masih berisi penanda konflik: Use Edited File ditolak.
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Edit))).unwrap() else { panic!("harus tetap konflik") };
    let e = k.galat.as_ref().unwrap().to_string();
    assert!(e.contains("Conflict markers remain"), "{e}");
    assert!(!k.siap());
    let remote = p.parent().unwrap().join("remote.git");
    let lama = head(&remote);
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Lanjut)).unwrap() else { panic!("harus tetap konflik") };
    assert!(k.galat.is_some() && !k.siap());
    assert_eq!(head(&remote), lama); // belum push
    // Bersihkan penanda lalu pakai hasil suntingan.
    fs::write(p.join("a"), "hasil suntingan").unwrap();
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Edit))).unwrap() else { panic!("harus tetap konflik") };
    assert!(k.siap());
    let Hasil::Selesai(_) = jalankan(&r, Tugas::Atasi(k, Aksi::Lanjut)).unwrap() else { panic!("harus selesai") };
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "hasil suntingan");
    assert_eq!(head(&p), head(&p.parent().unwrap().join("remote.git")));
}

#[test]
fn konflik_file_biner_tetap_utuh() {
    let (_t, p, lain) = repo_dengan_remote();
    fs::write(p.join("b"), b"\x00biner awal\x00").unwrap();
    jalan(&p, &["add", "b"]);
    jalan(&p, &["commit", "-m", "biner"]);
    jalan(&p, &["push", "origin", "main"]);
    jalan(&lain, &["pull", "origin", "main"]);
    fs::write(lain.join("b"), b"\x00biner remote\x00").unwrap();
    jalan(&lain, &["commit", "-am", "biner lain"]);
    jalan(&lain, &["push", "origin", "main"]);
    fs::write(p.join("b"), b"\x00biner lokal\x00").unwrap();
    let r = tinjau(&p, Cara::Sync).unwrap();
    let Hasil::Konflik(k) = jalankan(&r, tugas_buat(&r, &[true])).unwrap() else { panic!("harus konflik") };
    assert_eq!([k.files[0].path.as_str()], ["b"]);
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Lokal))).unwrap() else { panic!("harus tetap konflik") };
    assert_eq!(fs::read(p.join("b")).unwrap(), b"\x00biner lokal\x00");
    let Hasil::Selesai(_) = jalankan(&r, Tugas::Atasi(k, Aksi::Lanjut)).unwrap() else { panic!("harus selesai") };
    assert_eq!(fs::read(p.join("b")).unwrap(), b"\x00biner lokal\x00");
    assert_eq!(head(&p), head(&p.parent().unwrap().join("remote.git")));
}

#[test]
fn konflik_perubahan_luar_ditolak() {
    let (_t, p, lain) = repo_dengan_remote();
    let (r, k, _) = konflik(&p, &lain, "lokal", "remote");
    // Perubahan staging dari luar Togok membatalkan pilihan.
    fs::write(p.join("c"), "di luar").unwrap();
    jalan(&p, &["add", "c"]);
    let e = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Lokal))).unwrap_err().to_string();
    assert!(e.contains("Staged files changed outside"), "{e}");
}

#[test]
fn batal_kembali_ke_keadaan_sebelum_sync() {
    let (_t, p, lain) = repo_dengan_remote();
    let (r, k, lokal) = konflik(&p, &lain, "lokal", "remote");
    let asal = jalan(&p, &["rev-parse", "origin/main"]);
    // Setengah dikerjakan: satu file sudah dipilih, satu file bebas belum di-track.
    fs::write(p.join("z"), "bebas").unwrap();
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Lokal))).unwrap() else { panic!("harus konflik") };
    let Hasil::Selesai(x) = jalankan(&r, Tugas::Atasi(k, Aksi::Batal)).unwrap() else { panic!("harus selesai") };
    assert!(x.to_string().contains("aborted"), "{x}");
    assert_eq!(jalan(&p, &["rev-parse", "HEAD"]), lokal);
    assert!(!p.join(".git/MERGE_HEAD").exists());
    assert!(!p.join(".git/togok-sync").exists());
    assert_eq!(jalan(&p, &["status", "--porcelain", "--untracked-files=no"]), "");
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "lokal");
    assert!(p.join("z").exists());
    // Remote tidak tersentuh.
    assert_eq!(jalan(&p, &["rev-parse", "origin/main"]), asal);
}

#[test]
fn sync_tertunda_dikenali_dan_dilanjutkan_setelah_dibuka_lagi() {
    let (_t, p, lain) = repo_dengan_remote();
    let (_r, _k, _) = konflik(&p, &lain, "lokal", "remote");
    // Togok ditutup: Konflik hilang dari memori, penanda dan merge tinggal di disk.
    let k = sync_tertunda(&p).unwrap().expect("sync tertunda harus dikenali");
    assert_eq!(k.files.len(), 1);
    assert_eq!(k.files[0].path, "a");
    let r = tinjau_sinkron(&p).unwrap();
    let k = Box::new(k);
    let Hasil::Konflik(k) = jalankan(&r, Tugas::Atasi(k, Aksi::Pilih(0, Pilihan::Lokal))).unwrap() else { panic!("harus konflik") };
    let Hasil::Selesai(_) = jalankan(&r, Tugas::Atasi(k, Aksi::Lanjut)).unwrap() else { panic!("harus selesai") };
    assert_eq!(jalan(&p, &["rev-parse", "HEAD"]), jalan(&p, &["rev-parse", "origin/main"]));
    // Setelah push, tidak ada sync tertunda lagi.
    assert!(sync_tertunda(&p).unwrap().is_none());
}

#[test]
fn penanda_basi_dihapus_saat_diperiksa() {
    let (_t, p, _lain) = repo_dengan_remote();
    fs::write(p.join(".git/togok-sync"), "basi").unwrap();
    assert!(sync_tertunda(&p).unwrap().is_none());
    assert!(!p.join(".git/togok-sync").exists());
}

fn repo_dengan_remote() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let (t, p) = repo();
    let remote = pasang(&p);
    jalan(&p, &["push", "-u", "origin", "main"]);
    let lain = p.parent().unwrap().join("lain");
    siapkan(&lain);
    jalan(&lain, &["remote", "add", "origin", remote.to_str().unwrap()]);
    jalan(&lain, &["pull", "origin", "main"]);
    (t, p, lain)
}

/// Konflik ubah/ubah pada `a` dengan commit lokal baru di sisi `p`.
fn konflik(p: &Path, lain: &Path, lokal: &str, remote: &str) -> (Tinjauan, Box<Konflik>, String) {
    fs::write(lain.join("a"), remote).unwrap();
    jalan(lain, &["commit", "-am", "remote"]);
    jalan(lain, &["push", "origin", "main"]);
    fs::write(p.join("a"), lokal).unwrap();
    let r = tinjau(p, Cara::Sync).unwrap();
    let Hasil::Konflik(k) = jalankan(&r, tugas_buat(&r, &[true])).unwrap() else {
        panic!("sync harus berhenti pada konflik");
    };
    let lokal_id = head(p).unwrap();
    (r, k, lokal_id)
}

/// Remote menghapus `a`, lokal mengubahnya.
fn konflik_hapus_remote(p: &Path, lain: &Path) -> (Tinjauan, Box<Konflik>) {
    jalan(lain, &["rm", "a"]);
    jalan(lain, &["commit", "-m", "hapus a"]);
    jalan(lain, &["push", "origin", "main"]);
    fs::write(p.join("a"), "lokal").unwrap();
    let r = tinjau(p, Cara::Sync).unwrap();
    let Hasil::Konflik(k) = jalankan(&r, tugas_buat(&r, &[true])).unwrap() else {
        panic!("sync harus berhenti pada konflik");
    };
    (r, k)
}
