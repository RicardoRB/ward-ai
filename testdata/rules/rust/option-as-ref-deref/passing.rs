fn view(name: &Option<String>, items: &Option<Vec<u32>>) {
    let a = name.as_deref();
    let b = name.as_ref().map(|s| s.len());
    let c = items.as_ref().map(|v| v.first());
    let d = name.as_ref().map(|s| other.as_str());
    let e = name.as_ref().filter(|s| s.is_empty());
    let text = "name.as_ref().map(String::as_str)";
    // name.as_ref().map(String::as_str)
    let _ = (a, b, c, d, e, text);
}
