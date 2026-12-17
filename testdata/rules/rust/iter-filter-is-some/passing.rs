fn values(items: Vec<Option<u32>>) -> Vec<u32> {
    items.into_iter().flatten().collect()
}

fn other(items: Vec<Option<u32>>, wanted: Option<u32>) -> usize {
    items.iter().filter(|x| wanted.is_some()).count()
}

fn unwrapped(items: Vec<Option<u32>>) -> Vec<u32> {
    items.into_iter().filter(Option::is_some).map(Option::unwrap).collect()
}

fn text() -> &'static str {
    ".filter(Option::is_some)"
}
// .filter(Option::is_some)
