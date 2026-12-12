#[test]
#[should_panic]
fn fails() {
    panic!("boom");
}

#[should_panic]
#[test]
fn also_fails() {
    panic!("boom");
}
