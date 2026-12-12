fn trim(line: &str, other: &str) -> &str {
    if let Some(rest) = line.strip_prefix("cmd:") {
        return rest;
    }
    if line.starts_with("cmd:") {
        return &other[4..];
    }
    if line.starts_with("cmd:") {
        return &line[..4];
    }
    let text = "if line.starts_with(\"cmd:\") { &line[4..] }";
    // if line.starts_with("cmd:") { &line[4..] }
    let _ = text;
    line
}
