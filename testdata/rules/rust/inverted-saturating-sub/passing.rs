fn gap(a: u32, b: u32) -> u32 {
    if a > b {
        a.saturating_sub(b)
    } else {
        0
    }
}

fn gap_less(low: u32, high: u32) -> u32 {
    if low < high {
        high.saturating_sub(low)
    } else {
        1
    }
}

fn other(a: u32, b: u32, c: u32) -> u32 {
    if a > b {
        c.saturating_sub(a)
    } else {
        0
    }
}

fn text() {
    let note = "if a > b { b.saturating_sub(a) }";
    // if a > b { b.saturating_sub(a) }
    let _ = note;
}
