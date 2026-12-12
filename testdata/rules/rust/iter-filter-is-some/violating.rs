fn values(items: Vec<Option<u32>>) -> Vec<Option<u32>> {
    items.into_iter().filter(Option::is_some).collect()
}

fn closure(items: Vec<Option<u32>>) -> usize {
    items.iter().filter(|x| x.is_some()).count()
}
