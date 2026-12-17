fn describe(value: Option<u32>, limit: u32) -> u32 {
    let a = match value {
        Some(1) => 1,
        Some(n) if n == limit => 2,
        Some(n) if n > 1 => 3,
        _ => 0,
    };
    let note = "Some(n) if n == 1";
    // Some(n) if n == 1
    a + note.len() as u32
}
