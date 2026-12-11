fn grow(mut a: u32, b: u32) -> u32 {
    a += a + b;
    a *= a * b;
    a -= a - b;
    a += b + a;
    a
}
