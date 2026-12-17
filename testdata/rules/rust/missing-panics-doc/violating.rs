pub fn first(items: &[u8]) -> u8 {
    *items.first().unwrap()
}

pub fn must(items: &[u8]) {
    if items.is_empty() {
        panic!("no items");
    }
}

pub fn checked(left: u8, right: u8) {
    assert_eq!(left, right);
}
