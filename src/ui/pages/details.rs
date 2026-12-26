//! Daftar item satu grup atau satu jenis proyek.
use super::*;

impl Jendela {
    pub(in crate::ui) fn rincian(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let mut isi: Vec<(&Id, &Item)> = k.items.iter().filter(|(id, i)| self.tampil(**id, i)).collect();
        if isi.is_empty() && self.layar == Layar::Besar && self.filter_file.aktif() {
            return self.kosong_filter(p);
        }
        if isi.is_empty() {
            return self.tanpa_hasil(p, &k, cx);
        }
        let bagian = |i: &Item| (i.level == Level::Catatan, i.dipakai.is_some(), i.level, i.terkunci, i.diabaikan, i.berisiko, i.kategori == Kategori::Active);
        if self.layar == Layar::Besar {
            self.filter_file.urut_file(&mut isi);
        } else {
            isi.sort_by_key(|(id, i)| (bagian(i), std::cmp::Reverse(i.ukuran), **id));
        }
        let urutan: Arc<[Id]> = isi.iter().filter(|(_, i)| i.bisa()).map(|(id, _)| **id).collect();
        let kecuali = self.pusat.cfg.kecuali.daftar();
        let proyek = self.proyek_terbuka().is_some();
        let mut d = div().flex().flex_col().when(proyek, |d| d.child(self.rekap_proyek(p, &isi)).child(self.alasan_git(p, k.boleh_atur_folder(), cx)).child(self.perintah_proyek(p, cx)));
        let mut level = None;
        for (id, i) in isi {
            if level != Some(bagian(i)) {
                level = Some(bagian(i));
                let (judul, tulisan) = match i.level {
                    _ if i.dipakai.is_some() => (t!("In use, quit the app first"), p.kuning),
                    _ if i.terkunci => (t!("Blocked by macOS"), p.kuning),
                    _ if i.diabaikan => (t!("Ignored, not scanned"), p.redup),
                    _ if i.berisiko => (t!("Review local work before removing these projects"), p.galat),
                    Level::Aman => (t!("Safe, rebuilt automatically"), p.hijau),
                    Level::Tinjau if i.kategori == Kategori::Active => (t!("In active projects, needs your review"), p.kuning),
                    Level::Tinjau => (t!("Needs your review"), p.kuning),
                    Level::Catatan if i.kategori == Kategori::Active => (t!("In active projects, protected"), p.redup),
                    Level::Catatan if i.kategori == Kategori::Project => (t!("Protected, cannot be selected"), p.redup),
                    Level::Catatan => (t!("Information only, cannot be selected"), p.redup),
                };
                d = d.child(components::judul_bagian(tulisan, judul.to_string()));
            }
            let (id, bisa, lokasi, sorot) = (*id, i.bisa(), i.path.clone(), p.sorot);
            let boleh_kecuali = i.level != Level::Catatan || kecuali.contains(&i.path);
            let dicentang = if self.dipilih.contains(&id) { "✓" } else { "" };
            let ket = if i.terakhir.is_empty() || i.diabaikan || i.terkunci { i.alasan.to_string() } else { format!("{} ({})", i.alasan, i.terakhir) };
            let ket = if proyek {
                let jenis = if i.dependensi { t!("Dependencies") } else { t!("Build output") };
                format!("{jenis} · {} · {ket}", i.jenis)
            } else { ket };
            let folder = self.layar == Layar::Besar && i.folder;
            // alasan proyek berisiko sudah menyebutnya, dan di Big files sama untuk semua baris
            let dampak = jelaskan([i]).filter(|_| i.level != Level::Catatan && !i.berisiko && i.kategori != Kategori::Besar);
            d = d.child(
                div().id(("item", id as usize)).group(BARIS).flex().items_center().gap_3().px_3().py(px(6.)).rounded_lg()
                    .menu_path(&lokasi, boleh_kecuali, cx)
                    .when(bisa, |d| {
                        let urutan = urutan.clone();
                        d.cursor_pointer().tab_index(0).hover(move |s| s.bg(sorot)).fokus(p, move |s| s.bg(sorot)).on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                            selection::pilih(&mut s.dipilih, &mut s.patokan.item, &urutan, &id, ev.modifiers());
                            s.pilihan_berubah(cx);
                        }))
                    })
                    .child(div().flex_none().size(px(15.)).when(bisa, |d| d.child(components::kotak(p, dicentang))))
                    .child(
                        div().flex_1().min_w_0().text_sm().text_color(p.redup)
                            .when(folder, |d| d.child(div().text_color(p.kuning).font_weight(FontWeight::SEMIBOLD).child(t!("Entire folder").to_string())))
                            .child(components::path(p, self.pusat.cfg.singkat(&i.path)))
                            .child(div().keterangan().when(i.berisiko, |d| d.text_color(p.galat)).child(ket))
                            .children(dampak.map(|(teks, berisiko)| {
                                div().debug_selector(move || format!("dampak-{id}")).keterangan().when(berisiko, |d| d.text_color(p.kuning)).child(teks.to_string())
                            }))
                            .children(match (&i.dipakai, k.tertahan.get(&id)) {
                                (Some(s), _) => Some((p.kuning, s.clone())),
                                (None, Some(s)) => Some((p.galat, t!("Not moved: {0}", s.clone()))),
                                _ => None,
                            }.map(|(warna, s)| div().keterangan().text_color(warna).child(s.to_string()))),
                    )
                    .when(boleh_kecuali, |d| {
                        d.child(Self::kecualikan_ini(p, ("kecuali", id as usize), self.pusat.cfg.singkat(&i.path), vec![i.path.clone()], &kecuali, cx))
                    })
                    .when(!i.diabaikan && !i.terkunci, |d| d.child(components::ukuran(i.ukuran)))
                    .when(i.terkunci, |d| {
                        let izin = components::tombol(p, ("izin", id as usize), t!("Allow..."), true);
                        d.child(components::petunjuk(izin, t!("Open Full Disk Access in System Settings")).on_click(cx.listener(|s, _, _, cx| s.buka_izin(Izin::Disk, cx))))
                    })
                    .child(components::petunjuk(components::tombol(p, ("finder", id as usize), t!("Show"), true), t!("Show in Finder")).on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        cx.reveal_path(&lokasi);
                    })),
            );
        }
        d
    }

    pub(in crate::ui) fn bilah_item(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        let k = self.pusat.lihat();
        if !k.items.iter().any(|(id, i)| self.tampil(*id, i) && i.bisa()) {
            return None;
        }
        let (ids, ukuran): (Vec<Id>, Vec<u64>) = k.items.iter().filter(|(id, i)| self.tampil(**id, i) && i.bisa() && self.dipilih.contains(id)).map(|(id, i)| (*id, i.ukuran)).unzip();
        let folder = ids.iter().filter(|id| k.items[id].folder).count();
        let dampak = jelaskan(sasaran_utama(ids.iter().map(|id| &k.items[id])));
        drop(k);
        let kerja = self.kerja();
        let bisa = !ids.is_empty() && kerja.is_none();
        let teks = if ids.is_empty() { t!("Nothing selected on this page") } else { t!("{0} selected on this page, {1}", item(ids.len()), ukuran_ui(ukuran.iter().sum())) };
        let teks = if self.layar == Layar::Besar && folder > 0 {
            t!("Files: {0} · Entire folders: {1} · {2} selected", ids.len() - folder, folder, ukuran_ui(ukuran.iter().sum()))
        } else { teks };
        // hanya yang terlihat di halaman ini, bukan pilihan di halaman lain
        let bilah = components::bilah_dampak(p, teks, dampak);
        if kerja == Some(Kerja::Bersihkan) {
            return Some(bilah.child(self.tombol_berjalan(p, "menyimpan", sebutan(Kerja::Bersihkan))));
        }
        Some(bilah.child(components::tombol_stash(p, ids.len(), bisa).when(bisa, |d| {
            d.on_click(cx.listener(move |s, _, _, cx| {
                s.selesai = false;
                let ids = ids.clone();
                s.mulai(|x| x.bersihkan(ids), cx);
            }))
        })))
    }
}
