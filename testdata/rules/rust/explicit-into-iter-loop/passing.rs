fn show(items: Vec<u32>) {
    for item in items {
        println!("{item}");
    }
    for item in items.iter() {
        println!("{item}");
    }
    let all: Vec<u32> = items.into_iter().collect();
}

fn text() -> &'static str {
    "for item in items.into_iter() {}"
}
// for item in items.into_iter() {}
