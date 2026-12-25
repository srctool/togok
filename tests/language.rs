use togok::language::Teks;
use togok::t;

#[test]
fn teks_dirakit_dengan_benar() {
    let x = Teks::gabung(vec![t!("no remote"), t!("{0} stashes", 3usize)], "; ");
    assert_eq!(t!("{1}, {0}", x, "a").to_string(), "a, no remote; 3 stashes");
    assert_eq!(t!("in use by {0}", "~/{0}/a").to_string(), "in use by ~/{0}/a"); // path tidak ikut diganti
    assert_eq!(t!("{0} {9} {", 1usize).to_string(), "1 {9} {");
}
