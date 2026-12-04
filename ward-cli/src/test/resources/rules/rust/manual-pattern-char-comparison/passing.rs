pub fn parts(text: &str) -> usize {
    let a = text.split(['a', 'b']).count();
    let b = text.find(|c: char| c == ',' || c.is_whitespace()).unwrap_or(0);
    let c = text.trim_start_matches(|c: char| c == ' ' || c == 'x' && b > 1);
    let d = text.trim_matches(|c| c == 'a' || c == 'b');
    a + b + c.len() + d.len()
}
