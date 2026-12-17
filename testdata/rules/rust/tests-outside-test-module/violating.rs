pub fn double(value: u32) -> u32 {
    value * 2
}

#[test]
fn doubles() {
    assert_eq!(double(2), 4);
}

mod helpers {
    #[test]
    fn nested() {}
}
