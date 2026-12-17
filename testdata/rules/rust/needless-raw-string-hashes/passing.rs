fn paths() -> (&'static str, &'static str, &'static str) {
    (r"a\b", r#"say "hi""#, r##"a "# b"##)
}

fn text() -> &'static str {
    "r#\"abc\"#"
}
// r#"abc"#
