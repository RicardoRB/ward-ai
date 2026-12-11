fn plain() -> u32 {
    1
}

fn variable(x: Option<u32>) -> u32 {
    x.unwrap()
}

fn mapped() -> Option<u32> {
    Some(1).map(|x| x + 1)
}

fn result(x: Result<u32, String>) -> u32 {
    x.expect("fails")
}

fn text() -> &'static str {
    "Some(1).unwrap()"
}
// Some(1).unwrap()
