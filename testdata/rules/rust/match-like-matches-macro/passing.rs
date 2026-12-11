pub fn is_one(n: u32) -> bool {
    matches!(n, 1)
}

pub fn label(n: u32) -> &'static str {
    match n {
        1 => "one",
        _ => "many",
    }
}

// 1 => true, _ => false
pub fn described() -> &'static str {
    "1 => true, _ => false"
}
