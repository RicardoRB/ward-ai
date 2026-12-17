fn pick(items: &[String]) -> Option<String> {
    let first = items.iter().next().cloned();
    let owned: Vec<String> = items.iter().cloned().collect();
    let big = items.iter().filter(|s| s.len() > 3).cloned().count();
    let note = "items.iter().cloned().next()";
    // items.iter().cloned().next()
    let _ = (big, owned, note);
    first
}
