pub fn show(value: Option<u8>, result: Result<u8, String>) -> u8 {
    if value.is_some() {
        let inner = value.unwrap();
        return inner;
    }
    if result.is_ok() {
        result.expect("checked")
    } else {
        0
    }
}
