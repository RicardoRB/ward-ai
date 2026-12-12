fn parts(text: &str) -> usize {
    let two = text.split(|c| c == 'a' || c == 'b').count();
    let three = text.trim_matches(|c| c == 'x' || c == 'y' || c == 'z').len();
    two + three
}
