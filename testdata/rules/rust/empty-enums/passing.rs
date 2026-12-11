enum Single {
    Only,
}

struct Never(());

fn text() -> &'static str {
    "enum Never {}"
}
// enum Never {}
