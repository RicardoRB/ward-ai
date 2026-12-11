pub fn drop_one(mut i: u32) -> u32 {
    i = i.saturating_sub(1);
    i
}

pub fn other(mut i: u32) -> u32 {
    if i != 5 {
        i -= 1;
    }
    i
}

// if i != 0 { i -= 1; }
pub fn described() -> &'static str {
    "if i != 0 { i -= 1; }"
}
