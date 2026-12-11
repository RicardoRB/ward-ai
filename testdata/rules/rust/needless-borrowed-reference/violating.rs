pub fn names(items: &[(u32, u32)]) -> Vec<u32> {
    items.iter().map(|&ref pair| pair.0).collect()
}
