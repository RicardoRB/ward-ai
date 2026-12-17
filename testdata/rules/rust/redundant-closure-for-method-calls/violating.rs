pub fn lengths(items: Vec<String>) -> Vec<usize> {
    items.iter().map(|item| item.len()).collect()
}

pub fn lower(items: Vec<String>) -> Vec<String> {
    items.into_iter().map(|item| item.to_lowercase()).collect()
}
