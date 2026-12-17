pub fn longest<'a: 'b, 'b>(value: &'a str) -> &'b str {
    value
}

pub fn fixed(value: &'static str) -> &'static str {
    value
}

pub fn one_way<'a: 'b, 'b, 'c: 'b>(left: &'a str, right: &'c str) -> &'b str {
    if left.is_empty() { right } else { left }
}

// fn x<'a: 'static>() {}
pub const TEXT: &str = "fn x<'a: 'static>() {}";
