pub fn checks(c: char, b: u8) -> usize {
    let mut found = 0;
    if c.is_ascii_lowercase() {
        found += 1;
    }
    if ('a'..'z').contains(&c) {
        found += 1;
    }
    if ('a'..='f').contains(&c) {
        found += 1;
    }
    if matches!(c, 'a'..='z' | '0'..='9') {
        found += 1;
    }
    if matches!(b, b'a'..=b'f') {
        found += 1;
    }
    if (1..=9).contains(&b) {
        found += 1;
    }
    found
}
