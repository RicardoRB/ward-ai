pub fn lengths(items: Vec<String>) -> Vec<usize> {
    items.iter().map(String::len).collect()
}

pub fn extra(items: Vec<String>) -> Vec<bool> {
    items.iter().map(|item| item.starts_with('a')).collect()
}

pub fn other(items: Vec<String>, shift: usize) -> Vec<usize> {
    items.iter().map(|item| shift.min(item.len())).collect()
}

pub fn text() -> &'static str {
    // v.map(|x| x.len())
    "v.map(|x| x.len())"
}
