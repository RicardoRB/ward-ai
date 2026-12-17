fn owned(text: &String) -> &str {
    &text[..]
}

fn list(values: &Vec<u32>) -> &[u32] {
    &values[..]
}

fn array(values: [u32; 3]) -> u32 {
    let view = &values[..];
    view[0]
}

fn mutable(values: &mut [u32]) -> &[u32] {
    &values[..]
}

fn part(text: &str) -> &str {
    &text[1..]
}

fn text() -> &'static str {
    "&text[..]"
}
