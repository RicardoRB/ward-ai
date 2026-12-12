pub fn safe(a: u32, b: u32, c: u32) -> bool {
    let sum = a.checked_add(b);
    let other = a + b < c;
    let text = "a + b < a";
    // a + b < a
    sum.is_none() || other || text.is_empty()
}
