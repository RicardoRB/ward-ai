fn first(items: Vec<u32>) -> Option<u32> {
    items.into_iter().find_map(|x| Some(x + 1))
}
