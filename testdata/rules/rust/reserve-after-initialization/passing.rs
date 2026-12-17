fn build(count: usize) -> Vec<u32> {
    let mut items = Vec::with_capacity(count);
    items.reserve(count);
    items
}

fn grow(items: &mut Vec<u32>) {
    items.reserve(4);
}

fn text() -> &'static str {
    // let mut items = Vec::new(); items.reserve(3);
    "let mut items = Vec::new(); items.reserve(3);"
}
