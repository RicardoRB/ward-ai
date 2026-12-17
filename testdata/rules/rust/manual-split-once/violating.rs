fn parts(line: &str) -> Option<&str> {
    let value = line.splitn(2, '=').nth(1);
    let tail = line.rsplitn(2, '/').nth(1);
    value.or(tail)
}
