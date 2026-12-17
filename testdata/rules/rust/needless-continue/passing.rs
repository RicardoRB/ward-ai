pub fn run(items: &[u32]) {
    for item in items {
        if *item == 0 {
            continue;
        }
        println!("{item}");
    }
}

// continue;
pub fn described() -> &'static str {
    "continue;"
}
