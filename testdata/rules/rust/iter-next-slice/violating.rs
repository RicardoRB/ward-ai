fn head(values: &[u32], list: Vec<u32>) -> Option<&u32> {
    let a = values[..].iter().next();
    list[..].iter().next().or(a)
}
