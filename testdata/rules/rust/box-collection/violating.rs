struct Holder {
    items: Box<Vec<u32>>,
    name: Box<String>,
}

fn boxed(x: Box<std::collections::HashMap<u32, u32>>) -> usize {
    x.len()
}
