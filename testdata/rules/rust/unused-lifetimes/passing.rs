pub fn first<'a>(value: &'a str) -> &'a str {
    value
}

pub fn third<'a, 'b>(left: &'a str, right: &'b str) -> usize {
    left.len() + right.len()
}

// fn fourth<'z>() {}
pub const TEXT: &str = "fn fifth<'z>() {}";
