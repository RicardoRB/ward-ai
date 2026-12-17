pub fn whole(left: u32, right: u32) -> u32 {
    let sum = left + right;
    let product = 3 * 4;
    sum * product
}

pub fn compare(value: f64) -> bool {
    value > 0.5
}

pub fn text() -> &'static str {
    // value * 0.5
    "value * 0.5"
}
