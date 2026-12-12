fn show(items: &[u32]) {
    for (_, item) in items.iter().enumerate() {
        println!("{item}");
    }
}
