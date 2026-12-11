use regex::Regex;

fn plain() -> Regex {
    Regex::new("abc").unwrap()
}

fn anchored() -> Regex {
    Regex::new("^abc$").unwrap()
}

fn starts() -> Regex {
    Regex::new("^abc").unwrap()
}
// stays high certainty: Regex::new with a literal pattern
