fn head(text: &str) -> &[u8] {
    text[1..3].as_bytes()
}

fn tail(text: &str) -> &[u8] {
    text[2..].as_bytes()
}
