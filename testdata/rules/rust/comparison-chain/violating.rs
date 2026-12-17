fn order(a: u32, b: u32) -> u32 {
    if a > b {
        1
    } else if a < b {
        2
    } else {
        3
    }
}

fn reversed(a: u32, b: u32) -> u32 {
    if a < b {
        1
    } else if b < a {
        2
    } else {
        0
    }
}
