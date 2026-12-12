fn pick(a: Option<u32>) -> u32 {
    a.unwrap_or(1)
}

fn other(a: Option<u32>, b: Option<u32>) -> u32 {
    a.or(b).unwrap()
}

fn text() -> &'static str {
    "a.or(Some(1)).unwrap()"
}
// a.or(Some(1)).unwrap()
