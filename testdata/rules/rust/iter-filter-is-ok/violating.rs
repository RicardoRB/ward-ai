fn values(items: Vec<Result<u32, String>>) -> Vec<Result<u32, String>> {
    items.into_iter().filter(Result::is_ok).collect()
}

fn closure(items: Vec<Result<u32, String>>) -> usize {
    items.iter().filter(|x| x.is_ok()).count()
}
