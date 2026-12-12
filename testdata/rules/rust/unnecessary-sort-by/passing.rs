fn order(items: &mut Vec<u32>) {
    items.sort();
    items.sort_by_key(|a| std::cmp::Reverse(*a));
}

fn other(items: &mut Vec<(u32, u32)>) {
    items.sort_by(|a, b| a.1.cmp(&b.1));
    items.sort_by(|a, b| a.cmp(&items_len()));
}

fn items_len() -> (u32, u32) {
    (0, 0)
}

fn text() -> &'static str {
    "items.sort_by(|a, b| a.cmp(b))"
}
// items.sort_by(|a, b| a.cmp(b))
