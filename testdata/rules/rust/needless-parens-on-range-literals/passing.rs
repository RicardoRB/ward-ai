pub fn count() -> usize {
    (0..10).count()
}

pub fn computed(end: usize) -> usize {
    (0..(end + 1)).count()
}

pub fn method(items: &[u8]) -> usize {
    (0..items.len()).count()
}

// (0..(10)).count()
pub fn described() -> &'static str {
    "(0..(10)).count()"
}
