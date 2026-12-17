fn values(items: Vec<Result<u32, String>>) -> Vec<u32> {
    items.into_iter().flatten().collect()
}

fn other(items: Vec<Result<u32, String>>, wanted: Result<u32, String>) -> usize {
    items.iter().filter(|x| wanted.is_ok()).count()
}

fn unwrapped(items: Vec<Result<u32, String>>) -> Vec<u32> {
    items.into_iter().filter(Result::is_ok).map(Result::unwrap).collect()
}

fn text() -> &'static str {
    ".filter(Result::is_ok)"
}
// .filter(Result::is_ok)
