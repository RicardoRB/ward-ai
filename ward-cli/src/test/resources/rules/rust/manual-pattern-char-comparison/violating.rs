pub fn parts(text: &str) -> usize {
    let a = text.split(|c: char| c == 'a' || c == 'b').count();
    let b = text.find(|c| c == ',' || c == ';').unwrap_or(0);
    let c = text.trim_start_matches(|c| c == ' ' || c == '\t' || c == '\n');
    let d = text.split(|c: char| c == 'a').count();
    a + b + c.len() + d
}
