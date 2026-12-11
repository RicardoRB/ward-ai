pub fn first<'input>(x: &'input str) -> &'input str {
    x
}

pub fn anon(x: &str) -> &str {
    x
}

pub fn fixed(x: &'static str) -> &'static str {
    x
}

// fn first<'a>(x: &'a str)
pub fn described() -> &'static str {
    "fn first<'a>(x: &'a str)"
}
