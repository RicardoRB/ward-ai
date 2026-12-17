fn pick(items: &[String]) -> Option<String> {
    let first = items.iter().cloned().next();
    let last = items.iter().cloned().last();
    let big = items.iter().cloned().filter(|s| s.len() > 3).count();
    let _ = big;
    first.or(last)
}
