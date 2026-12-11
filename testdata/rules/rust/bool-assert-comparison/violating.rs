fn checks(done: bool) {
    assert_eq!(done, true);
    assert_ne!(false, done);
    debug_assert_eq!(done, false, "still running");
}
