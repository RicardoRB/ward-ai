pub fn other_operand(x: u32, y: u32) -> u32 {
    x & y.wrapping_neg()
}

pub fn mask(x: u32) -> u32 {
    x & 0xff
}
