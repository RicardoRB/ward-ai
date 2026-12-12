fn pick(values: &[u32], text: &str) -> (u32, &str) {
    let a = values[2];
    let b = &text[1..3];
    (a, b)
}
