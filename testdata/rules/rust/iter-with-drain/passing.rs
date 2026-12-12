fn consume(mut items: Vec<String>) {
    for item in items.drain(1..) {
        println!("{item}");
    }
    for item in items {
        println!("{item}");
    }
}

// for item in items.drain(..) in a comment
const NOTE: &str = "for item in items.drain(..)";
