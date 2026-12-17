pub fn last(items: &[u32]) -> Option<&u32> {
    items.iter().rev().next()
}
