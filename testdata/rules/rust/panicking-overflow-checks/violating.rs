pub fn wraps(a: u32, b: u32) -> bool {
    if a + b < a {
        return true;
    }
    a > a + b
}
