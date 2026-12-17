fn bits(a: u32, b: u32, c: u32) -> u32 {
    let first = a & b << 2;
    let second = a << 2 | c;
    let third = a ^ b >> 1;
    first + second + third
}
