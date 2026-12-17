pub fn width(x: u32) -> u32 {
    u32::BITS - x.leading_zeros()
}

pub fn unknown(x: Mystery) -> u32 {
    u64::BITS - x.leading_zeros()
}
