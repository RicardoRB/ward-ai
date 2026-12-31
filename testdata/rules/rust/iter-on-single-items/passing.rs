fn two() -> usize {
    [1, 2].into_iter().count()
}

fn once() -> usize {
    std::iter::once(1).count()
}

fn text() -> &'static str {
    "[1].into_iter()"
}
// [1].into_iter()

fn either(value: Option<u8>, flag: bool) {
    let a = match value {
        Some(x) => Some(x).into_iter(),
        None => None.into_iter(),
    };
    let b = if flag { Some(1).into_iter() } else { None.into_iter() };
}
