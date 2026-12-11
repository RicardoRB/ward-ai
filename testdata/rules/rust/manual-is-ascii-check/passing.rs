pub fn lower(c: char) -> bool {
    c.is_ascii_lowercase()
}

pub fn small(c: char) -> bool {
    ('a'..='f').contains(&c)
}

pub fn letters(c: char) -> bool {
    matches!(c, 'a'..='z' | 'A'..='Z')
}

// matches!(c, 'a'..='z') or ('0'..='9').contains(&c)
pub fn described() -> &'static str {
    "matches!(c, 'a'..='z') or ('0'..='9').contains(&c)"
}
