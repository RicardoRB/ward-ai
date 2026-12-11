fn plain(x: Option<u32>) -> u32 {
    x.unwrap_or(0)
}

struct Holder {
    inner: Option<Vec<Option<u32>>>,
    other: Result<Option<u32>, String>,
}

fn text() -> &'static str {
    "Option<Option<u32>>"
}
// Option<Option<u32>>
