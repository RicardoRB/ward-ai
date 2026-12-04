pub fn first(s: &str) -> &str {
    if s.starts_with("ab") {
        &s[2..]
    } else {
        s
    }
}

pub fn second(s: &str) -> &str {
    if s.ends_with("xy") {
        &s[..s.len() - 2]
    } else {
        s
    }
}
