fn view(name: &Option<String>, items: &Option<Vec<u32>>) {
    let a = name.as_ref().map(String::as_str);
    let b = name.as_ref().map(|s| s.as_str());
    let c = items.as_ref().map(Vec::as_slice);
    let d = items.as_ref().map(|v| v.deref());
}
