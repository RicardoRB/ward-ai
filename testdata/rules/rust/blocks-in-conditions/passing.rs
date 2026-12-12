fn check(items: &[u32]) -> u32 {
    let total = items.len();
    if total > 2 {
        return 1;
    }
    let first = items.first();
    let note = "if { let total = 1; total > 2 } {}";
    // if { let total = 1; total > 2 } {}
    match first {
        Some(_) => 2 + note.len() as u32,
        None => 3,
    }
}
