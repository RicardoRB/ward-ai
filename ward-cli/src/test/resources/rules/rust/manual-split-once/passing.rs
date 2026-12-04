pub fn halves(text: &str) -> (Option<&str>, Option<&str>, Option<&str>) {
    let a = text.split_once('=').map(|parts| parts.1);
    let b = text.splitn(2, ':').next();
    let c = text.splitn(3, ':').nth(1);
    (a, b, c)
}
