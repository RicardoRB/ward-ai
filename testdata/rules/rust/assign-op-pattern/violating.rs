struct Counter {
    total: u32,
}

fn bump(mut x: u32, counter: &mut Counter) -> u32 {
    x = x + 1;
    counter.total = counter.total * 2;
    x = x & 3;
    x
}
