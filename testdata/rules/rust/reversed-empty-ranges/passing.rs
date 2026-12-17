pub fn walk(end: u32) -> u32 {
    let text = "5..1";
    // 5..1
    let _ = text;
    let mut total = 0;
    for i in 1..5 {
        total += i;
    }
    for i in (1..5).rev() {
        total += i;
    }
    for i in 3..=3 {
        total += i;
    }
    for i in 5..end {
        total += i;
    }
    total
}
