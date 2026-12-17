fn first(input: &str) -> u32 {
    if let Ok(n) = input.parse::<u32>() {
        return n;
    }
    0
}

fn second(input: Option<u32>) -> u32 {
    if let Some(n) = input {
        return n;
    }
    1
}

fn third(input: &str) -> u32 {
    if let Some(n) = input.parse::<u32>().ok().map(|n| n + 1) {
        return n;
    }
    2
}

fn text() -> &'static str {
    "if let Some(n) = r.ok() {}"
}
// if let Some(n) = r.ok() {}
