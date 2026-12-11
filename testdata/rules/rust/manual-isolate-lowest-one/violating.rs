pub fn lowest(x: u32) -> u32 {
    x & x.wrapping_neg()
}

pub fn lowest_back(x: u32) -> u32 {
    x.wrapping_neg() & x
}
