fn values(items: Vec<Result<u32, String>>) -> Vec<u32> {
    items.into_iter().flatten().collect()
}

fn only_filter(items: Vec<Result<u32, String>>) -> Vec<Result<u32, String>> {
    items.into_iter().filter(Result::is_ok).collect()
}

fn other(items: Vec<Result<u32, String>>) -> Vec<u32> {
    items.into_iter().filter(Result::is_ok).map(|x| x.unwrap_or(0)).collect()
}

fn text() -> &'static str {
    ".filter(Result::is_ok).map(Result::unwrap)"
}
// .filter(Result::is_ok).map(Result::unwrap)
