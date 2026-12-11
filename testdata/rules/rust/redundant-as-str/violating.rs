fn bytes(text: String) -> usize {
    text.as_str().as_bytes().len()
}

fn empty(text: String) -> bool {
    text.as_str().is_empty()
}
