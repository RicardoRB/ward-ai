pub fn checks(c: char, b: u8, text: &str) -> usize {
    let mut found = 0;
    if ('a'..='z').contains(&c) {
        found += 1;
    }
    if ('A'..='Z').contains(&c) {
        found += 1;
    }
    if (b'0'..=b'9').contains(&b) {
        found += 1;
    }
    if matches!(c, 'a'..='z') {
        found += 1;
    }
    if matches!(c, 'a'..='z' | 'A'..='Z') {
        found += 1;
    }
    if matches!(c, '0'..='9' | 'a'..='f' | 'A'..='F') {
        found += 1;
    }
    if ('0'..='9').contains(&text.chars().next().unwrap_or('x')) {
        found += 1;
    }
    found
}
