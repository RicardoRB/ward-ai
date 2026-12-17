pub fn skipped() -> usize {
    [1, 2, 3].iter().skip(4).count()
}

pub fn taken() -> usize {
    let items = [1, 2, 3];
    items.into_iter().take(5).count()
}
