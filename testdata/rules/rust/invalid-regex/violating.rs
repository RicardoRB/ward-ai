use regex::Regex;

pub fn open() -> Regex {
    Regex::new("(unclosed").unwrap()
}

pub fn star() -> Regex {
    Regex::new(r"*").unwrap()
}
