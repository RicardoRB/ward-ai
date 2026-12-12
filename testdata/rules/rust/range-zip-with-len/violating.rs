fn pairs(items: &[u32], other: &[u32]) {
    for (a, i) in items.iter().zip(0..items.len()) {
        println!("{a} {i} {}", other[i]);
    }
}
