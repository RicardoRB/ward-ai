fn build() -> Vec<u32> {
    let mut items = vec![1, 2];
    items.push(3);
    items
}

fn later(extra: u32) -> Vec<u32> {
    let mut items = Vec::new();
    items.extend([1, 2]);
    items.push(extra);
    items
}

fn text() -> &'static str {
    // let mut items = Vec::new(); items.push(1);
    "let mut items = Vec::new(); items.push(1);"
}
