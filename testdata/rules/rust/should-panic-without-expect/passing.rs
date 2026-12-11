#[test]
#[should_panic(expected = "boom")]
fn fails() {
    panic!("boom");
}

#[test]
fn quiet() {}

fn text() -> &'static str {
    "#[should_panic]"
}
// #[should_panic]
