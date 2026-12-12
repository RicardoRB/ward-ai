pub fn walk(items: Vec<u32>) -> usize {
    items.into_iter().into_iter().count() + items.iter().into_iter().count()
}
