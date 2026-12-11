pub fn braces(a: u32) -> u32 {
    let x = a;
    let y = {
        let z = a + 1;
        z * 2
    };
    if a > 1 {
        return x + y;
    }
    0
}

// let x = { a };
pub fn described() -> &'static str {
    "let x = { a };"
}
