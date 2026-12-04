pub fn bytes() -> (&'static [u8], &'static [u8], &'static [u8]) {
    let a = "abc".as_bytes();
    let b = "line\n".as_bytes();
    let c = r"raw".as_bytes();
    (a, b, c)
}
