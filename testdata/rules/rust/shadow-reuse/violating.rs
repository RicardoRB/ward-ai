pub fn trimmed(text: &str) -> usize {
    let text = text.trim();
    text.len()
}

pub fn parsed(value: Option<u32>) -> Option<u32> {
    let value = value?;
    let value = value + 1;
    Some(value)
}

pub fn widen(count: u8) -> u32 {
    let count = u32::from(count);
    count
}
