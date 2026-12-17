fn count(limit: f64) -> u32 {
    let mut value = 0.0;
    let mut steps = 0;
    while value < 1.0 {
        value += limit;
        steps += 1;
    }
    while 5.0 > value {
        value += 1.0;
    }
    steps
}
