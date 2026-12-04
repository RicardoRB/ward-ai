pub fn other_length(s: &str) -> &str {
    if s.starts_with("ab") {
        &s[3..]
    } else {
        s
    }
}

pub fn strip(s: &str) -> &str {
    match s.strip_prefix("ab") {
        Some(rest) => rest,
        None => s,
    }
}
