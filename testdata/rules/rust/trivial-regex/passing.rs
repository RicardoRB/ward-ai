use regex::Regex;

fn digits() -> Regex {
    Regex::new("a+b").unwrap()
}

fn class() -> Regex {
    Regex::new("[abc]").unwrap()
}

fn dotted() -> Regex {
    Regex::new("a.c").unwrap()
}

fn text() -> &'static str {
    "Regex::new(\"abc\")"
}
// Regex::new("abc")
