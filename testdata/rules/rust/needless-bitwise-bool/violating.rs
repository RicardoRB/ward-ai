fn check(a: u32, b: u32) -> bool {
    let both = (a > 1) & (b < 2);
    let either = (a == 1) | (b != 2);
    both || either
}
