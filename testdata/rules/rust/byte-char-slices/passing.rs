fn magic() -> &'static [u8] {
    b"png"
}

fn mixed(n: u8) -> [u8; 2] {
    [b'p', n]
}

fn owned() -> [u8; 3] {
    [b'p', b'n', b'g']
}

fn text() -> &'static str {
    "&[b'p', b'n']"
}
// &[b'p', b'n']
