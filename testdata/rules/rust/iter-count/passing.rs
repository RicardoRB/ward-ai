fn size(items: &[u32]) -> usize {
    items.len()
}

fn filtered(items: &[u32]) -> usize {
    items.iter().filter(|x| **x > 1).count()
}

fn text() -> &'static str {
    "v.iter().count()"
}
// v.iter().count()
