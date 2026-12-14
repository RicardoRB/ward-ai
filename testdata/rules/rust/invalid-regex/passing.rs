use regex::Regex;

pub fn word() -> Regex {
    Regex::new(r"\w+").unwrap()
}

pub fn dynamic(text: &str) -> Regex {
    Regex::new(text).unwrap()
}

pub fn mine() -> Matcher {
    Matcher::new("(")
}
