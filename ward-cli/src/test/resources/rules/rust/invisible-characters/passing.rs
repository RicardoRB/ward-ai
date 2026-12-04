pub fn escaped() -> &'static str {
    "a\u{200B}b"
}

pub fn plain() -> &'static str {
    "café – text"
}

pub fn joined_emoji() -> &'static str {
    // a comment may hold ​ without a finding
    "❤‍🔥"
}
