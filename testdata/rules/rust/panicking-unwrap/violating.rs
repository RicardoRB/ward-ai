pub fn show(value: Option<u8>, result: Result<u8, String>) -> u8 {
    if value.is_none() {
        let inner = value.unwrap();
        return inner;
    }
    if result.is_err() {
        result.unwrap()
    } else {
        0
    }
}
