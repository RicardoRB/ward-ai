fn greet(name: &str) -> String {
    let template = "hello {name}, you have {count} new messages";
    let _ = name;
    template.to_owned()
}

fn width() -> &'static str {
    "value: {amount:>8}"
}
