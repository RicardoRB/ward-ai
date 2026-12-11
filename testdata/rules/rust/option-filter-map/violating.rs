fn values(items: Vec<Option<u32>>) -> Vec<u32> {
    items.into_iter().filter(Option::is_some).map(Option::unwrap).collect()
}

fn closure(items: Vec<Option<u32>>) -> Vec<u32> {
    items.into_iter().filter(|x| x.is_some()).map(|x| x.unwrap()).collect()
}
