fn slices(name: Option<String>, count: Option<u32>) {
    let a: &[String] = name.as_ref().map_or(&[], std::slice::from_ref);
    let b: &[u32] = count.as_ref().map(std::slice::from_ref).unwrap_or_default();
    let c: &[u32] = count.as_ref().map(std::slice::from_ref).unwrap_or(&[]);
    let _ = (a, b, c);
}
