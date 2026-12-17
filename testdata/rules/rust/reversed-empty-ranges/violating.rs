pub fn walk() -> u32 {
    let mut total = 0;
    for i in 5..1 {
        total += i;
    }
    for i in 0x10..=0x2 {
        total += i;
    }
    total
}
