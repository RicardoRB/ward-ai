fn ends(values: &[u32], text: &str) {
    let last = values.iter().last();
    let letter = text.chars().last();
    let _ = (last, letter);
}
