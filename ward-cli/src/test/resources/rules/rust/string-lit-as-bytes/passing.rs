pub fn bytes(dynamic: &str) -> (&[u8], &'static [u8], &'static [u8]) {
    let a = dynamic.as_bytes();
    let b = b"abc";
    let c = "caf\u{e9}".as_bytes();
    (a, b, c)
}
