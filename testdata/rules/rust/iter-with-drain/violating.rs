fn consume(mut items: Vec<String>) {
    for item in items.drain(..) {
        println!("{item}");
    }
}
