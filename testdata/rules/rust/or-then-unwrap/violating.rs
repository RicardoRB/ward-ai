fn pick(a: Option<u32>) -> u32 {
    a.or(Some(1)).unwrap()
}

fn result(a: Result<u32, String>) -> u32 {
    a.or(Ok(1)).unwrap()
}
