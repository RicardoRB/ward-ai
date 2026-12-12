fn pair(first: Option<u32>, second: Option<u32>) -> Option<(u32, u32)> {
    first.and_then(|a| second.map(|b| (a, b)))
}
