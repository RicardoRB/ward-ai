pub fn header() -> &'static [u8] {
    b"GET /"
}

pub fn dynamic(text: &str) -> &[u8] {
    text.as_bytes()
}

pub fn wide() -> &'static [u8] {
    "caf\u{e9}".as_bytes()
}

pub fn accented() -> &'static [u8] {
    "café".as_bytes()
}

// "GET /".as_bytes()
pub fn described() -> &'static str {
    "\"GET /\".as_bytes()"
}
