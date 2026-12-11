fn middle(a: u32, b: u32) -> u32 {
    let third = (a + b) / 3;
    let single = a / 2;
    let product = (a * b) / 2;
    let text = "(a + b) / 2";
    // (a + b) / 2
    third + single + product + text.len() as u32
}
