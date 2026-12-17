pub fn consume(text: String) -> usize {
    text.len()
}

pub fn once(name: String) -> usize {
    consume(name.clone())
}

pub fn twice(label: String) -> usize {
    let first = consume(label.clone());
    first + consume(label.clone())
}

pub fn local() -> usize {
    let items = vec![1, 2, 3];
    let total: usize = items.clone().len();
    total
}
