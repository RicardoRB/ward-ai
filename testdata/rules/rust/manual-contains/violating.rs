fn has(values: &[u32], wanted: &u32) -> (bool, bool) {
    let a = values.iter().any(|v| v == wanted);
    let b = values.iter().any(|v| wanted == v);
    (a, b)
}
