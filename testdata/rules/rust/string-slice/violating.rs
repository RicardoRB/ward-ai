pub fn pieces(text: &str) -> [&str; 4] {
    let head = &text[..3];
    let tail = &text[3..];
    let middle = &text[1..=2];
    let all = &text[..];
    [head, tail, middle, all]
}
