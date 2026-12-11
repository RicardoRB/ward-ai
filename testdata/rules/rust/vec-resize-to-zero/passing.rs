fn grow(items: &mut Vec<u32>) {
    items.resize(4, 1);
}

fn clear(items: &mut Vec<u32>) {
    items.clear();
}

fn text() -> &'static str {
    "items.resize(0, 1)"
}
// items.resize(0, 1)
