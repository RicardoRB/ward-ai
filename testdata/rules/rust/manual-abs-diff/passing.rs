pub fn gap(a: u32, b: u32) -> u32 {
    a.abs_diff(b)
}

pub fn clipped(a: u32, b: u32) -> u32 {
    if a > b { a - b } else { 0 }
}

pub fn wrong_order(a: u32, b: u32) -> u32 {
    if a > b { b - a } else { a - b }
}

// if a > b { a - b } else { b - a }
pub fn described() -> &'static str {
    "if a > b { a - b } else { b - a }"
}
