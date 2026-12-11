fn next(items: Vec<u32>) -> Vec<u32> {
    items.into_iter().map(|x| x + 1).collect()
}

fn small(items: Vec<u32>) -> Vec<u32> {
    items.into_iter().filter_map(|x| if x < 3 { Some(x) } else { None }).collect()
}

fn text() -> &'static str {
    ".filter_map(|x| Some(x))"
}
// .filter_map(|x| Some(x))
