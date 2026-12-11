fn size(items: &[u32]) -> usize {
    items.iter().count()
}

fn size_mut(items: &mut Vec<u32>) -> usize {
    items.iter_mut().count()
}
