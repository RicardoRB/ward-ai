fn pairs(items: &[u32], other: &[u32]) {
    for (i, a) in items.iter().enumerate() {
        println!("{a} {i} {}", other[i]);
    }
    for (a, i) in items.iter().zip(0..other.len()) {
        println!("{a} {i}");
    }
}

fn text() -> &'static str {
    "items.iter().zip(0..items.len())"
}
// items.iter().zip(0..items.len())
