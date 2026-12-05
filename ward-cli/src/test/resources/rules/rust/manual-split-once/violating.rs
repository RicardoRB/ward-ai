pub fn halves(text: &str) -> (Option<&str>, Option<&str>, Option<&str>) {
    let a = text.splitn(2, '=').nth(1);
    let b = text.rsplitn(2, ':').nth(1);
    let c = text.splitn(2, "::").nth(1);
    (a, b, c)
}
