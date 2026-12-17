pub fn differ(a: u32, b: u32) -> bool {
    a != b
}

pub fn order(a: f32, b: f32) -> bool {
    !(a < b)
}

pub fn both(a: bool, b: bool) -> bool {
    !(a && b)
}

// !(a == b)
pub fn described() -> &'static str {
    "!(a == b)"
}
