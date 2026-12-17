pub fn check(a: u8, b: u8) {
    assert!(a < b);
    assert_eq!(a, b);
    debug_assert_ne!(a, b,);
    assert_eq!(a, b);
}
