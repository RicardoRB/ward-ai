pub fn empty() -> Vec<u32> {
    Vec::new()
}

pub fn sized() -> Vec<u32> {
    Vec::with_capacity(8)
}

// Vec::with_capacity(0)
pub fn described() -> &'static str {
    "Vec::with_capacity(0)"
}
