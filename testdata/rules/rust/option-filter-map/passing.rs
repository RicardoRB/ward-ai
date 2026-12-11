fn values(items: Vec<Option<u32>>) -> Vec<u32> {
    items.into_iter().flatten().collect()
}

fn only_filter(items: Vec<Option<u32>>) -> Vec<Option<u32>> {
    items.into_iter().filter(Option::is_some).collect()
}

fn other(items: Vec<Option<u32>>) -> Vec<u32> {
    items.into_iter().filter(Option::is_some).map(|x| x.unwrap_or(0)).collect()
}

fn text() -> &'static str {
    ".filter(Option::is_some).map(Option::unwrap)"
}
// .filter(Option::is_some).map(Option::unwrap)
