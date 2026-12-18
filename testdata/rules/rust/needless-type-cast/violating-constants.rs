pub fn product() -> usize {
    let cells: u8 = 3 * 4;
    cells as usize + cells as usize
}

pub fn parenthesised() -> i64 {
    let delta: i32 = -(2 + 5);
    delta as i64 * 2
}

pub fn narrow_float() -> f64 {
    let half = 0.5f32;
    half as f64 + half as f64
}

pub fn wide_float() -> f32 {
    let quarter: f64 = 0.25;
    quarter as f32 * 2.0
}

pub fn dividing() -> u64 {
    let part = 100u32 / 4 % 7;
    part as u64
}
