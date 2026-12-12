fn flatten(items: Vec<Option<u32>>) -> Vec<u32> {
    items.into_iter().filter_map(|x| x).collect()
}

fn by_path(items: Vec<Option<u32>>) -> Vec<u32> {
    items.into_iter().filter_map(std::convert::identity).collect()
}
