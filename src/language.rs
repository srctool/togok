//! Semua teks untuk pengguna dibuat lewat `t!`, berbahasa Inggris. Kalau nanti perlu bahasa lain,
//! terjemahannya cukup dicari di `Teks::fmt`; teksnya sendiri menjadi kunci.
use std::borrow::Cow;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Teks {
    isi: Cow<'static, str>,
    args: Vec<Teks>,
}

impl Teks {
    /// `{0}`, `{1}`, dan seterusnya diganti dengan args.
    pub fn kunci(isi: impl Into<Cow<'static, str>>, args: Vec<Teks>) -> Self {
        Self { isi: isi.into(), args }
    }

    pub fn gabung(daftar: Vec<Teks>, pemisah: &str) -> Self {
        let pola: Vec<_> = (0..daftar.len()).map(|n| format!("{{{n}}}")).collect();
        Self { isi: pola.join(pemisah).into(), args: daftar }
    }
}

impl fmt::Display for Teks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut sisa: &str = &self.isi;
        if self.args.is_empty() {
            return f.write_str(sisa); // bisa berupa path yang memuat kurung kurawal
        }
        while let Some(a) = sisa.find('{') {
            f.write_str(&sisa[..a])?;
            let akhir = sisa[a..].find('}').map(|z| a + z);
            match akhir.and_then(|z| sisa[a + 1..z].parse::<usize>().ok()).and_then(|n| self.args.get(n)) {
                Some(t) => {
                    write!(f, "{t}")?;
                    sisa = &sisa[akhir.unwrap_or(a) + 1..];
                }
                None => {
                    f.write_str("{")?;
                    sisa = &sisa[a + 1..];
                }
            }
        }
        f.write_str(sisa)
    }
}

macro_rules! mentah {
    ($($t:ty),*) => { $(impl From<$t> for Teks {
        fn from(x: $t) -> Self { Self { isi: x.to_string().into(), args: vec![] } }
    })* };
}
mentah!(String, &String, &str, usize, i64);

/// `t!("{0} items", n)`: teks untuk pengguna.
#[macro_export]
macro_rules! t {
    ($k:literal $(, $a:expr)* $(,)?) => { $crate::language::Teks::kunci($k, vec![$($crate::language::Teks::from($a)),*]) };
}
