//! Python package names: how requirements spell them and how lockfiles normalize them.

/// The lower-case name with every run of `-`, `_` and `.` turned into one `-` (PEP 503).
pub fn normalize(name: &str) -> String {
    let mut result = String::with_capacity(name.len());
    let mut separator = false;
    for character in name.chars().flat_map(char::to_lowercase) {
        if matches!(character, '-' | '_' | '.') {
            if !separator {
                result.push('-');
            }
            separator = true;
        } else {
            result.push(character);
            separator = false;
        }
    }
    result
}

/// The normalized name a requirement string starts with; `None` when it does not start with one.
pub fn name_of(requirement: &str) -> Option<String> {
    let text = requirement.trim_start();
    let mut chars = text.char_indices();
    let (_, first) = chars.next()?;
    if !first.is_ascii_alphanumeric() {
        return None;
    }
    let end = chars.find(|(_, c)| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))).map_or(text.len(), |(index, _)| index);
    Some(normalize(&text[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_normalized_by_runs_of_separators() {
        assert_eq!(normalize("Typing_Extensions"), "typing-extensions");
        assert_eq!(normalize("a-._b"), "a-b");
        assert_eq!(normalize("ABC"), "abc");
    }

    #[test]
    fn a_requirement_starts_with_its_name() {
        assert_eq!(name_of("  Requests[socks]>=2"), Some("requests".to_owned()));
        assert_eq!(name_of("zope.interface==5"), Some("zope-interface".to_owned()));
        assert_eq!(name_of("x"), Some("x".to_owned()));
        assert_eq!(name_of("-r other.txt"), None);
        assert_eq!(name_of(""), None);
    }
}
