pub fn exact(small: u8) -> (i64, i32) {
    let literal = 7 as i32;
    let wide = i64::from(small);
    (wide, literal)
}

pub fn text() -> &'static str {
    // wide as i32
    "wide as i32"
}
