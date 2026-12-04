pub fn bigger_step(mut x: u8) -> u8 {
    if x != u8::MAX {
        x += 2;
    }
    x
}

pub fn other_bound(mut x: u8) -> u8 {
    if x != 5 {
        x += 1;
    }
    x
}
