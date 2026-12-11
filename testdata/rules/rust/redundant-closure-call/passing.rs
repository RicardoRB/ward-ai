pub fn call() -> u32 {
    let f = || 1;
    f()
}

pub fn parens() -> u32 {
    (1 + 2) * 3
}

// (|| 1)()
pub fn described() -> &'static str {
    "(|| 1)()"
}
