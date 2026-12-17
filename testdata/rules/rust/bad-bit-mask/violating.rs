fn masks(x: u32) -> bool {
    let a = (x & 1) == 2;
    let b = x & 0xf0 == 0x0f;
    let c = (x | 4) == 3;
    let d = (x & 7) < 8;
    let e = (x & 7) != 8;
    a || b || c || d || e
}
