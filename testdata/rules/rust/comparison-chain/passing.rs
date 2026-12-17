fn order(a: u32, b: u32, c: u32) -> u32 {
    if a > b {
        1
    } else if a < c {
        2
    } else {
        3
    }
}

fn matched(a: u32, b: u32) -> u32 {
    match a.cmp(&b) {
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Greater => 2,
        std::cmp::Ordering::Equal => 3,
    }
}

fn text() -> &'static str {
    // if a > b { 1 } else if a < b { 2 } else { 3 }
    "if a > b { 1 } else if a < b { 2 } else { 3 }"
}
