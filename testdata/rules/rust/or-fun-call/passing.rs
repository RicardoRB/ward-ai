fn fallbacks(name: Option<String>, count: Option<u32>) {
    let a = name.unwrap_or_default();
    let b = count.ok_or_else(make_error);
    let c = count.or(Some(3));
    let d = count.unwrap_or(7);
    let text = "name.unwrap_or(String::new())";
    // name.unwrap_or(String::new())
    let _ = (a, b, c, d, text);
}
