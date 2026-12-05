pub fn text() -> (&'static str, &'static str, &'static str) {
    let a = concat!("one");
    let b = concat!('c');
    let c = concat!(1);
    (a, b, c)
}
