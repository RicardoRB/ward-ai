pub fn check(a: u8, b: u8) {
    assert!(a < b, "a must be below b");
    assert_eq!(a, b, "a and b differ");
    debug_assert_ne!(a, b, "a and b match");
    assert!(a < b, "{}", a);
}

// assert!(a < b);
pub const TEXT: &str = "assert!(a < b);";
