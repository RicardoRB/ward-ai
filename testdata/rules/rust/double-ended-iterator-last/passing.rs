fn ends(values: &[u32], text: &str) {
    let last = values.iter().next_back();
    let letters = text.chars().map(|c| c.len_utf8()).last();
    let note = "values.iter().last()";
    // values.iter().last()
    let _ = (last, letters, note);
}
