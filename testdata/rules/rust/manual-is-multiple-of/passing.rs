fn even(a: u32, b: u32) -> bool {
    let odd = a % 2 == 1;
    let scaled = a % b > 0;
    let multiple = a.is_multiple_of(b);
    let sum = a + b == 0;
    let text = "a % 2 == 0";
    // a % 2 == 0
    odd && scaled && multiple && sum && text.is_empty()
}

fn signed(idx: i32, key: &i64, total: usize) -> bool {
    let val = next_value();
    let mut found = idx % 2 == 0 || key % 2 == 0 || val % 2 == 0;
    for i in 0..50 {
        found |= i % 2 == 0 && cast(i as u64);
    }
    for (_, count) in pairs(total) {
        found |= count % 4 == 0;
    }
    found
}
