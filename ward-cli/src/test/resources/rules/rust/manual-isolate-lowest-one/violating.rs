pub fn first(x: u32) -> u32 {
    x & x.wrapping_neg()
}

pub fn second(x: i32) -> i32 {
    x & x.wrapping_neg()
}
