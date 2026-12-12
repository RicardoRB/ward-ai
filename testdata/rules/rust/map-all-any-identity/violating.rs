fn check(items: &[u32]) -> bool {
    let any = items.iter().map(|n| *n > 1).any(|hit| hit);
    let all = items.iter().map(|n| *n > 1).all(|hit| hit);
    any && all
}
