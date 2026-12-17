fn check(left: u32, right: u32, ready: bool) {
    assert_eq!(left, right);
    assert_ne!(left, right, "they must differ");
    assert!(left < right);
    assert!(left == right && ready);
    assert!(ready);
    let note = "assert!(left == right)";
    // assert!(left == right);
    let _ = note;
}
