fn count(text: &str) -> usize {
    let mut chars = text.chars().peekable();
    let mut total = 0;
    while let Some(_) = chars.next() {
        total += 1;
    }
    total
}
