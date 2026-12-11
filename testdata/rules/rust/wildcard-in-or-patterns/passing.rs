pub fn name(n: u32) -> &'static str {
    match n {
        1 | 2 => "small",
        _ => "other",
    }
}

// 1 | _ => "other"
pub fn described() -> &'static str {
    "1 | _ => other"
}
