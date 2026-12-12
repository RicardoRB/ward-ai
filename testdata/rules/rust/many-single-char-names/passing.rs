pub fn few(a: u8, b: u8) -> u8 {
    let c = a;
    let d = b;
    c + d
}

pub fn named(left: u8, right: u8) -> u8 {
    let sum = left + right;
    let twice = sum * 2;
    twice
}

pub fn text() -> &'static str {
    // let a = b; let c = d; let e = f;
    "let a = b; let c = d; let e = f;"
}
