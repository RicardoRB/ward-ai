pub fn longest<'a: 'static>(value: &'a str) -> &'a str {
    value
}

pub fn same<'a: 'b, 'b: 'a>(value: &'a str) -> &'b str {
    value
}
