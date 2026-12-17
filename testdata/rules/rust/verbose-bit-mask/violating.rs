fn low(x: u32) -> (bool, bool, bool) {
    let a = x & 7 == 0;
    let b = (x & 0xff) != 0;
    let c = (x & 15) == 0;
    (a, b, c)
}
