const COLUMNS: u8 = 6;
const ROWS: u8 = 40;

pub fn overflows_the_target() -> u8 {
    let total: u32 = 100 * 3;
    total as u8
}

pub fn negative_to_unsigned() -> u32 {
    let delta: i32 = -(2 + 5);
    delta as u32
}

pub fn inexact_float() -> f64 {
    let tenth = 0.1f32;
    tenth as f64 + tenth as f64
}

pub fn inexact_wide_float() -> f32 {
    let tenth: f64 = 0.1;
    tenth as f32 * 2.0
}

pub fn runtime_value(count: u8) -> usize {
    let doubled = count * 2;
    doubled as usize
}

pub fn call_result() -> u64 {
    let size = COLUMNS.pow(2);
    size as u64
}

pub fn from_a_constant() -> usize {
    let width = COLUMNS;
    width as usize * 2
}

pub fn from_constants() -> u64 {
    let area = COLUMNS * ROWS;
    area as u64 + area as u64
}

pub fn constant_from_another_file() -> usize {
    let width = crate::sizes::WIDTH;
    width as usize
}

pub fn division_by_zero_is_not_a_number() -> u64 {
    let part = ROWS / (ROWS - ROWS + 0);
    part as u64
}

pub fn two_targets() -> u64 {
    let step = COLUMNS * 2;
    step as u64 + step as u32 as u64
}

pub fn used_without_a_cast() -> u64 {
    let step = COLUMNS + 1;
    u64::from(step) + step as u64
}

pub fn float_to_integer() -> u8 {
    let ratio = 2.0f32;
    ratio as u8
}
