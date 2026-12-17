fn flatten(items: Vec<Option<u32>>) -> Vec<u32> {
    items.into_iter().flatten().collect()
}

fn changed(items: Vec<Option<u32>>) -> Vec<u32> {
    items.into_iter().filter_map(|x| x.map(|v| v + 1)).collect()
}

fn other_name(items: Vec<(u32, u32)>) -> Vec<u32> {
    items.into_iter().filter_map(|(a, _b)| Some(a)).collect()
}

fn text() -> &'static str {
    "it.filter_map(|x| x)"
}
// it.filter_map(|x| x)
