use fancy_regex::Regex as Fancy;
use regex::Regex;

pub fn phone() -> Regex {
    Regex::new(r"^\d{3}-\d{4}$").unwrap()
}

pub fn classes() -> Regex {
    Regex::new(r"[[:alpha:]]+[^\]]*[a-z&&[^aeiou]]").unwrap()
}

pub fn lazy() -> Regex {
    Regex::new("a+?b*?c{2,3}?").unwrap()
}

pub fn named() -> Regex {
    Regex::new(r"(?P<year>\d{4})-(?<month>\d{2})").unwrap()
}

pub fn flags() -> Regex {
    Regex::new("(?i)abc(?s:.)\\.\\d").unwrap()
}

pub fn unicode() -> Regex {
    Regex::new(r"\p{Greek}\x41\u{41}\<word\>").unwrap()
}

pub fn from_argument(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

pub fn lookaround_with_a_crate_that_has_it() -> Fancy {
    Fancy::new("foo(?=bar)(a)\\1").unwrap()
}
