pub fn bump(mut i: u32) -> u32 {
    i = i.saturating_add(1);
    i
}

pub fn other(mut i: u32, limit: u32) -> u32 {
    if i != limit {
        i += 1;
    }
    i
}

// if i != u32::MAX { i += 1; }
pub fn described() -> &'static str {
    "if i != u32::MAX { i += 1; }"
}
