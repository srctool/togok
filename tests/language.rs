use togok::language::Text;
use togok::t;

#[test]
fn text_assembled_with_true() {
    let x = Text::merge(vec![t!("no remote"), t!("{0} stashes", 3usize)], "; ");
    assert_eq!(t!("{1}, {0}", x, "a").to_string(), "a, no remote; 3 stashes");
    assert_eq!(t!("in use by {0}", "~/{0}/a").to_string(), "in use by ~/{0}/a"); 
    assert_eq!(t!("{0} {9} {", 1usize).to_string(), "1 {9} {");
}
