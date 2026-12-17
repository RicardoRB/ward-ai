fn checks(ready: bool) {
    assert!(ready);
    assert!(!ready, "not ready");
    debug_assert!(ready && true);
}

fn text() -> &'static str {
    "assert!(true)"
}
// assert!(true)

fn unreachable_state(state: u8) {
    match state {
        0 => {}
        n => debug_assert!(false, "inconsistent state: {n}"),
    }
}
