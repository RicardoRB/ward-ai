pub fn last(items: &[u32]) -> Option<&u32> {
    items.iter().next_back()
}

pub fn skipping(items: &[u32]) -> Option<&u32> {
    items.iter().rev().nth(1)
}

// items.iter().rev().next()
pub fn described() -> &'static str {
    "items.iter().rev().next()"
}
