fn check(left: u32, right: u32) {
    assert!(left == right);
    debug_assert!(left != right, "they must differ");
    let _ = || assert!(left == right);
}
