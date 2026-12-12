fn check(items: &[u32]) -> u32 {
    let first = items.first();
    let note = "match { let first = 1; first } {}";
    // match { let first = 1; first } {}
    match first {
        Some(_) => 2 + note.len() as u32,
        None => 3,
    }
}
