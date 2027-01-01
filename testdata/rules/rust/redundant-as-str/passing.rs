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

fn not_strings(value: Custom, letter: char) {
    let swapped = value.replace('a', "b");
    let _ = swapped.as_str().len();
    let joined = value.join(", ");
    let _ = joined.as_str().len();
    let lower = letter.to_lowercase();
    let _ = lower.as_str().len();
}

fn another_string_type(name: &SmolStr) {
    let lower = name.to_lowercase();
    let _ = lower.as_str().len();
    let upper = name.to_uppercase();
    let _ = upper.as_str().len();
}
