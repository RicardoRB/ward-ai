#[test]
#[ignore = "needs a network"]
fn slow() {}

#[test]
fn fast() {}

fn text() -> &'static str {
    "#[ignore]"
}
// #[ignore]
