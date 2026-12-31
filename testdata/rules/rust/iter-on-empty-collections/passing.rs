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

fn either(value: Option<u8>, flag: bool) {
    let a = match value {
        Some(x) => Some(x).into_iter(),
        None => None.into_iter(),
    };
    let b = if flag { Some(1).into_iter() } else { None.into_iter() };
}
