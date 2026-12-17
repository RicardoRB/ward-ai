fn values(items: Vec<Result<u32, String>>) -> Vec<u32> {
    items.into_iter().filter(Result::is_ok).map(Result::unwrap).collect()
}

fn closure(items: Vec<Result<u32, String>>) -> Vec<u32> {
    items.into_iter().filter(|x| x.is_ok()).map(|x| x.unwrap()).collect()
}
