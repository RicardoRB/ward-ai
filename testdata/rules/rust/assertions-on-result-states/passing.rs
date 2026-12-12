fn check(first: Result<u8, String>, second: Result<u8, String>) {
    first.unwrap();
    second.unwrap_err();
    assert!(first.is_ok(), "the first value was rejected");
    assert!(first.is_some_and_ok());
    let text = "assert!(first.is_ok());";
    // assert!(first.is_ok());
    let _ = text;
}
