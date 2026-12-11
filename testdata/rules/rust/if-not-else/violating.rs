fn pick(ready: bool) -> u32 {
    if !ready {
        1
    } else {
        2
    }
}

fn pick_two(a: u32, b: u32) -> u32 {
    if a != b {
        a
    } else {
        b
    }
}
