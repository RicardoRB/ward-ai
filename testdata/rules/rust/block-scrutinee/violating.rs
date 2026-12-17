fn check(items: &[u32]) -> u32 {
    match { let first = items.first(); first } {
        Some(_) => 2,
        None => 3,
    }
}
