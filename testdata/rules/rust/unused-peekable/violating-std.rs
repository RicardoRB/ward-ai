fn words(text: &str) -> usize {
    let parts = text.split(' ').peekable();
    parts.count()
}

fn bytes(data: &[u8]) -> usize {
    let mut it = data.iter().peekable();
    let mut total = 0;
    while let Some(_) = it.next() {
        total += 1;
    }
    total
}
