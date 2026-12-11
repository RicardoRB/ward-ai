fn first(input: &str) -> u32 {
    if let Some(n) = input.parse::<u32>().ok() {
        return n;
    }
    0
}

fn second(input: &str) -> u32 {
    while let Some(n) = input.parse::<u32>().ok() {
        return n;
    }
    1
}
