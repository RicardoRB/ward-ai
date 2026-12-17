pub fn exact(small: u8) -> (u32, u64) {
    let literal = 300 as u32;
    let wide = u32::from(small);
    (wide, u64::from(literal))
}

pub fn text() -> &'static str {
    // wide as u8
    "wide as u8"
}
