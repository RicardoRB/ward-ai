pub fn braces(a: u32) -> u32 {
    let x = { a };
    let y: u32 = { 5 };
    if { a > 1 } {
        return x + y;
    }
    0
}
