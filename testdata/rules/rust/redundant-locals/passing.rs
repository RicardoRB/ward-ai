fn shadow(value: u32) -> u32 {
    let other = value;
    let value: u64 = u64::from(value);
    let mut value = value;
    value += 1;
    let text = "let value = value;";
    // let value = value;
    let _ = (text, other);
    value as u32
}
