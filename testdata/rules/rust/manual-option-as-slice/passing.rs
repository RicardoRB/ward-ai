fn slices(name: Option<String>, count: Option<u32>) {
    let a: &[String] = name.as_slice();
    let b: &[u32] = count.as_ref().map_or(&[1], std::slice::from_ref);
    let c = count.as_ref().map(|n| n + 1);
    let text = "name.as_ref().map_or(&[], std::slice::from_ref)";
    // name.as_ref().map_or(&[], std::slice::from_ref)
    let _ = (a, b, c, text);
}
