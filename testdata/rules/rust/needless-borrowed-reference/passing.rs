pub fn names(items: &[(u32, u32)]) -> Vec<u32> {
    items.iter().map(|pair| pair.0).collect()
}

pub fn firsts(items: &[(u32, u32)]) -> Vec<u32> {
    items.iter().map(|&(first, _)| first).collect()
}

// |&ref pair| pair.0
pub fn described() -> &'static str {
    "|&ref pair| pair.0"
}
