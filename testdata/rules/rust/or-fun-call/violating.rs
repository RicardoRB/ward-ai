fn fallbacks(name: Option<String>, count: Option<u32>) {
    let a = name.unwrap_or(String::new());
    let b = count.ok_or(make_error());
    let c = count.or(lookup(3));
    let _ = (a, b, c);
}
