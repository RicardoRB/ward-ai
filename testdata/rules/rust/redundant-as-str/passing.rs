fn bytes(text: String) -> usize {
    text.as_bytes().len()
}

fn empty(text: String) -> bool {
    text.is_empty()
}

fn upper(text: String) -> String {
    text.as_str().to_uppercase()
}

fn text() -> &'static str {
    "text.as_str().is_empty()"
}
// text.as_str().is_empty()

fn headers(map: &HeaderMap, out: &mut Vec<u8>) {
    for (name, value) in map {
        out.extend_from_slice(name.as_str().as_bytes());
    }
}

fn newtype(id: &Identifier) -> usize {
    id.as_str().len()
}
