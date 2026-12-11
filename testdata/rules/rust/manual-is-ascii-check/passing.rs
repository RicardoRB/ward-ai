pub fn lower(c: char) -> bool {
    c.is_ascii_lowercase()
}

pub fn small(c: char) -> bool {
    ('a'..='f').contains(&c)
}

pub fn letters(c: char) -> bool {
    matches!(c, 'a'..='z' | 'A'..='Z')
}
