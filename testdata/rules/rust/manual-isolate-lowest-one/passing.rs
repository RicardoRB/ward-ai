pub fn lowest(x: u32) -> u32 {
    x.isolate_lowest_one()
}

pub fn other(x: u32, y: u32) -> u32 {
    x & y.wrapping_neg()
}

// x & x.wrapping_neg()
pub fn described() -> &'static str {
    "x & x.wrapping_neg()"
}
