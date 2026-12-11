fn copy(items: &[u32]) -> Vec<u32> {
    items.iter().copied().map(|x| x).collect()
}

fn by_path(items: &[u32]) -> Vec<u32> {
    items.iter().copied().map(std::convert::identity).collect()
}

fn option(x: Option<u32>) -> Option<u32> {
    x.map(|v| v)
}
