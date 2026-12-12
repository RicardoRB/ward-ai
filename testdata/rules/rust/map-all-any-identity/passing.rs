fn check(items: &[u32]) -> bool {
    let any = items.iter().any(|n| *n > 1);
    let negated = items.iter().map(|n| *n > 1).all(|hit| !hit);
    let other = items.iter().map(|n| *n > 1).any(|hit| hit && items.len() > 2);
    let note = "items.iter().map(|n| *n > 1).any(|hit| hit)";
    // items.iter().map(|n| *n > 1).any(|hit| hit)
    any && negated && other && note.is_empty()
}
