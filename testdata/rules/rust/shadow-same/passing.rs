fn view(text: String, other: String) -> usize {
    let text = &other;
    let length = &text;
    let text = text.clone();
    let literal = "let text = &text;";
    // let text = &text;
    text.len() + length.len() + literal.len()
}
