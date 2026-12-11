pub fn lower(c: char) -> bool {
    matches!(c, 'a'..='z')
}

pub fn digit(c: char) -> bool {
    ('0'..='9').contains(&c)
}

pub fn upper(b: u8) -> bool {
    matches!(b, b'A'..=b'Z')
}
