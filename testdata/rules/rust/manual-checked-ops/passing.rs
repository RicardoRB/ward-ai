fn ratios(a: u32, b: u32, c: u32) -> u32 {
    let x = a.checked_div(b).unwrap_or(0);
    let y = if c != 0 { a / b } else { 0 };
    let z = if b != 1 { a / b } else { 0 };
    let w = if b != 0 { a + b } else { 0 };
    let text = "if b != 0 { a / b } else { 0 }";
    // if b != 0 { a / b } else { 0 }
    let _ = text;
    x + y + z + w
}
