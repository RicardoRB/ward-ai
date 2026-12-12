pub fn show(value: Option<u8>, other: Option<u8>) -> u8 {
    let text = "if value.is_some() { value.unwrap() }";
    // if value.is_some() { value.unwrap() }
    let _ = text;
    if let Some(inner) = value {
        return inner;
    }
    if value.is_some() {
        let inner = other.unwrap();
        return inner;
    }
    if value.is_none() {
        return other.unwrap();
    }
    0
}
