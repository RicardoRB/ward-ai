fn check(first: Result<u8, String>, second: Result<u8, String>) {
    assert!(first.is_ok());
    debug_assert!(second.is_err());
}
