pub fn pair(a: Option<u32>, b: Option<u32>) -> Option<(u32, u32)> {
    a.zip(b)
}

pub fn none() -> Option<u32> {
    None
}

// a.zip(None)
pub fn described() -> &'static str {
    "a.zip(None)"
}
