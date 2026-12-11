fn flatten(items: Vec<Vec<u32>>) -> Vec<u32> {
    items.into_iter().flat_map(|x| x).collect()
}

fn by_path(items: Vec<Vec<u32>>) -> Vec<u32> {
    items.into_iter().flat_map(std::convert::identity).collect()
}
