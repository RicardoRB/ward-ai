fn items(values: &[u32]) -> usize {
    values.iter().count()
}

fn one() -> usize {
    std::iter::empty::<u32>().count()
}

fn text() -> &'static str {
    "[].iter()"
}
// [].iter()
