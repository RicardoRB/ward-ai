//! `bad-dunder-method-name` on names at the edge of what counts as a double-underscore name.
use super::common::lines;

fn method(name: &str) -> Vec<usize> {
    lines("bad-dunder-method-name", &format!("class A:\n    def {name}(self):\n        pass\n"))
}

#[test]
fn only_a_name_longer_than_four_characters_between_double_underscores_is_checked() {
    assert!(method("____").is_empty());
    assert_eq!(method("__x__"), vec![2]);
    assert!(method("__init__").is_empty());
}
