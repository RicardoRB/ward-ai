fn show(items: &[u32]) {
    for item in items.iter() {
        println!("{item}");
    }
    for (index, item) in items.iter().enumerate() {
        println!("{index} {item}");
    }
    for (index, _) in items.iter().enumerate() {
        println!("{index}");
    }
}

fn text() -> &'static str {
    "for (_, item) in items.iter().enumerate() {}"
}
// for (_, item) in items.iter().enumerate() {}
