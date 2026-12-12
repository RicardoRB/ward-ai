pub fn walk(items: Vec<u32>) -> usize {
    let text = "items.into_iter().into_iter()";
    // items.into_iter().into_iter()
    text.len() + items.iter().count() + items.into_iter().count()
}
