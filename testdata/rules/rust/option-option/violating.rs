fn nested(x: Option<Option<u32>>) -> u32 {
    x.flatten().unwrap_or(0)
}

struct Holder {
    inner: Option<Option<String>>,
}
