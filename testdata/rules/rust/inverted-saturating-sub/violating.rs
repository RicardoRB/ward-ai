fn gap(a: u32, b: u32) -> u32 {
    if a > b {
        b.saturating_sub(a)
    } else {
        0
    }
}

fn gap_less(low: u32, high: u32) -> u32 {
    if low < high {
        low.saturating_sub(high)
    } else {
        1
    }
}
