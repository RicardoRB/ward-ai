fn second(items: &[u32]) -> Option<&u32> {
    items.iter().skip(1).next()
}

fn later(items: &[u32], n: usize) -> Option<u32> {
    items.iter().copied().skip(n).next()
}
