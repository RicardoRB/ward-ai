fn size(text: &str) -> usize {
    text.as_bytes().len()
}

fn blank(text: &str) -> bool {
    text.as_bytes().is_empty()
}
