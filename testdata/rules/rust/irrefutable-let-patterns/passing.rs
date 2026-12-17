pub fn bind(a: Option<u32>) -> u32 {
    if let Some(x) = a {
        return x;
    }
    if let None = a {
        return 0;
    }
    let y = 1;
    y
}

// if let x = a {}
pub fn described() -> &'static str {
    "if let x = a {}"
}
