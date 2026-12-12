fn parts(line: &str) -> Option<&str> {
    let value = line.split_once('=').map(|pair| pair.1);
    let third = line.splitn(3, '=').nth(1);
    let first = line.splitn(2, '=').nth(0);
    let note = "line.splitn(2, '=').nth(1)";
    // line.splitn(2, '=').nth(1)
    value.or(third).or(first).or(Some(note))
}
