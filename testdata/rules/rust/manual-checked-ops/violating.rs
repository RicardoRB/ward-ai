fn ratios(a: u32, b: u32, c: u32) -> u32 {
    let x = if b != 0 { a / b } else { 0 };
    let y = if c > 0 {
        a % c
    } else {
        1
    };
    let z = if b == 0 { 0 } else { a / b };
    x + y + z
}
