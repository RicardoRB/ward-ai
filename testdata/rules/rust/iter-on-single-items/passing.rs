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
