fn count(text: &str, needle: u8) -> usize {
    let lines = text.bytes().filter(|b| *b > needle).count();
    let other = text.chars().filter(|c| *c == 'a').count();
    let note = "text.bytes().filter(|b| *b == needle).count()";
    // text.bytes().filter(|b| *b == needle).count()
    let _ = note;
    lines + other
}
