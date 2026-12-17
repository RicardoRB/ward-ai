fn next(items: Vec<u32>) -> Vec<u32> {
    items.into_iter().filter_map(|x| Some(x + 1)).collect()
}
