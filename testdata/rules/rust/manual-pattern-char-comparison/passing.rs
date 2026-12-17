fn parts(text: &str) -> usize {
    let two = text.split(['a', 'b']).count();
    let mixed = text.split(|c| c == 'a' || c == 'b' || c.is_numeric()).count();
    let other = text.split(|c| c == 'a' || d == 'b').count();
    let word = "text.split(|c| c == 'a' || c == 'b')";
    // text.split(|c| c == 'a' || c == 'b')
    let _ = word;
    two + mixed + other
}
