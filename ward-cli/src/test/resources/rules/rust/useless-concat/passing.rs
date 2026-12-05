pub fn text() -> (&'static str, &'static str) {
    let a = concat!("one", "two");
    let b = concat!("n=", 1);
    (a, b)
}
