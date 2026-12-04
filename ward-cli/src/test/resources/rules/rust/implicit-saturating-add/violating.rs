pub fn first(mut x: u8) -> u8 {
    if x != u8::MAX {
        x += 1;
    }
    x
}

pub fn second(mut x: u32) -> u32 {
    if x < u32::MAX {
        x += 1;
    }
    x
}
