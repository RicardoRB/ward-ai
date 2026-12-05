pub fn digit(value: u8) -> bool {
    match value {
        0...9 => true,
        _ => false,
    }
}
