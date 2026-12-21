fn checks(done: bool, items: &[u8]) {
    assert_eq!(done, true);
    assert_ne!(false, done);
    assert_eq!(items.is_empty(), false);
    debug_assert_ne!(done, true, "still running");
}
