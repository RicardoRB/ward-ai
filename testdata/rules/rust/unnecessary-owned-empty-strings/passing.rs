fn show(text: &str) -> usize {
    text.len()
}

fn call() -> usize {
    show("") + show(&String::from("a")) + show(&"".to_owned().to_uppercase())
}

fn owned() -> String {
    String::new()
}

fn text() -> &'static str {
    "&String::new()"
}
// &String::new()
