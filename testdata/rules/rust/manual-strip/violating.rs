fn trim(line: &str) -> &str {
    if line.starts_with("cmd:") {
        return &line[4..];
    }
    if line.ends_with(".rs") {
        return &line[..line.len() - 3];
    }
    line
}
