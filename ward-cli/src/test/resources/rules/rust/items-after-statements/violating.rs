pub fn first() {
    let a = 1;
    const B: u32 = 2;
    let _ = a + B;
}

pub fn second() {
    println!("x");
    fn inner() {}
    inner();
    use std::fmt;
    let _: Option<fmt::Error> = None;
}
