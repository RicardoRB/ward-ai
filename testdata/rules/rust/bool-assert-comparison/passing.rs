fn checks(done: bool, other: bool) {
    assert!(done);
    assert!(!done);
    assert_eq!(done, other);
    assert_eq!(1, 1);
}

fn text() -> &'static str {
    "assert_eq!(done, true)"
}
// assert_eq!(done, true)
