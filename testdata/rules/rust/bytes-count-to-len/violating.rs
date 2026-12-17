fn size(text: &str) -> usize {
    text.bytes().count()
}

fn owned(text: String) -> usize {
    text.bytes().count()
}
