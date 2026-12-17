fn low(x: u32) -> (bool, bool, bool) {
    let a = x & 1 == 0;
    let b = (x & 6) == 0;
    let c = (x & 7) == 1;
    let text = "x & 7 == 0";
    // x & 7 == 0
    let _ = text;
    (a, b, c)
}
