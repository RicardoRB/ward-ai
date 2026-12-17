fn count(limit: f64) -> u32 {
    let mut value = 0.0;
    let mut steps = 0;
    while steps < 10 {
        value += limit;
        steps += 1;
    }
    while value < limit {
        value += 1.0;
    }
    let text = "while value < 1.0 {}";
    // while value < 1.0 {}
    let _ = text;
    steps
}
