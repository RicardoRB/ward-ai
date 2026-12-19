pub fn local() -> [u8; 15] {
    let size: u16 = 15;
    [0; size as usize]
}

const WIDTH: u16 = 15;

pub fn cells() -> usize {
    WIDTH as usize * 2 + WIDTH as usize
}

pub fn suffixed() -> u64 {
    let step = 4u8;
    step as u64 + step as u64
}

pub fn negative() -> i64 {
    let offset = -3_i32;
    offset as i64 + offset as i64
}

pub fn floats() -> f64 {
    let ratio = 8_i32;
    ratio as f64 * ratio as f64
}
