fn names() -> (&'static str, &'static str, &'static str) {
    (r"a\b", r#"say "hi""#, "plain")
}

fn text() -> &'static str {
    "r\"abc\""
}
// r"abc"
