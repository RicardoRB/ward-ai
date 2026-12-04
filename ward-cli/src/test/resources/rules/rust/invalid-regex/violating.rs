use regex::{Regex, RegexBuilder, RegexSet};

pub fn unbalanced() -> Regex {
    Regex::new("(abc").unwrap()
}

pub fn unclosed_class() -> Regex {
    Regex::new(r"[a-z").unwrap()
}

pub fn dangling() -> Regex {
    Regex::new("*abc").unwrap()
}

pub fn lookahead() -> Regex {
    Regex::new(r"foo(?=bar)").unwrap()
}

pub fn backreference() -> Regex {
    Regex::new(r"(a)\1").unwrap()
}

pub fn builder() -> RegexBuilder {
    RegexBuilder::new("a{3,2}")
}

pub fn set() -> RegexSet {
    RegexSet::new(&["ok", "(bad"]).unwrap()
}

pub fn escaped() -> Regex {
    Regex::new("\\d+)").unwrap()
}

pub fn undefined_escape() -> Regex {
    Regex::new(r"\Zend").unwrap()
}
