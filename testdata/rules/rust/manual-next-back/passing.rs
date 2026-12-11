pub fn last(items: &[u32]) -> Option<&u32> {
    items.iter().next_back()
}

pub fn skipping(items: &[u32]) -> Option<&u32> {
    items.iter().rev().nth(1)
}
