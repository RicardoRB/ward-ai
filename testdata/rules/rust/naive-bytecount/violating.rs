fn count(text: &str, needle: u8) -> usize {
    text.bytes().filter(|b| *b == needle).count()
}
