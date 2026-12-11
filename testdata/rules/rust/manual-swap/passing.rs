pub fn flip(mut a: u32, mut b: u32) -> (u32, u32) {
    std::mem::swap(&mut a, &mut b);
    (a, b)
}

pub fn rotate(mut a: u32, mut b: u32, mut c: u32) -> (u32, u32, u32) {
    let held = a;
    a = b;
    b = c;
    c = held;
    (a, b, c)
}

pub fn keeps(mut a: u32, b: u32) -> (u32, u32) {
    let held = a;
    a = b;
    (a, held)
}

// let held = a; a = b; b = held;
pub fn described() -> &'static str {
    "let held = a; a = b; b = held;"
}
