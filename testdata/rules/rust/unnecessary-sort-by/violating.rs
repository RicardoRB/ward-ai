fn order(items: &mut Vec<u32>) {
    items.sort_by(|a, b| a.cmp(b));
    items.sort_unstable_by(|a, b| a.cmp(&b));
    items.sort_by(|a, b| b.cmp(a));
}
