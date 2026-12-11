fn last(items: &Vec<u32>) -> Option<&u32> {
    items.last()
}

fn other(items: &Vec<u32>, others: &Vec<u32>) -> Option<&u32> {
    items.get(others.len() - 1)
}

fn two(items: &Vec<u32>) -> Option<&u32> {
    items.get(items.len() - 2)
}

fn text() -> &'static str {
    "v.get(v.len() - 1)"
}
// v.get(v.len() - 1)
