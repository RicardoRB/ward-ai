fn show(text: &str) -> usize {
    text.len()
}

fn call() -> usize {
    show(&String::new()) + show(&String::from("")) + show(&"".to_owned())
}
