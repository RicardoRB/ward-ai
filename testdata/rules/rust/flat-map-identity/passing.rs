fn flatten(items: Vec<Vec<u32>>) -> Vec<u32> {
    items.into_iter().flatten().collect()
}

fn changed(items: Vec<Vec<u32>>) -> Vec<u32> {
    items.into_iter().flat_map(|x| x.into_iter().rev()).collect()
}

fn text() -> &'static str {
    "it.flat_map(|x| x)"
}
// it.flat_map(|x| x)
