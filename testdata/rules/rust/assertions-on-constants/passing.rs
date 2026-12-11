fn checks(ready: bool) {
    assert!(ready);
    assert!(!ready, "not ready");
    debug_assert!(ready && true);
}

fn text() -> &'static str {
    "assert!(true)"
}
// assert!(true)
