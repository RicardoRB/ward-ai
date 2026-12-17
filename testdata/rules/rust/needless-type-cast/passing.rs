pub fn plain() -> usize {
    let size: usize = 15;
    size
}

pub fn mixed() -> u64 {
    let step: u8 = 4;
    step as u64 + u64::from(step)
}

pub fn different_targets() -> u64 {
    let step: u8 = 4;
    step as u64 + step as u32 as u64
}

pub fn wide_value() -> u8 {
    let big: u32 = 300;
    big as u8
}

pub fn changed() -> u64 {
    let mut count: u8 = 1;
    count += 1;
    count as u64
}

pub const SHARED: u16 = 15;

pub fn uses_shared() -> usize {
    SHARED as usize
}

pub fn not_a_literal(source: u8) -> u64 {
    let copy: u8 = source;
    copy as u64
}

pub fn negative_to_unsigned() -> u32 {
    let offset = -3_i32;
    offset as u32
}

pub fn large_to_float() -> f32 {
    let big = 16_777_217_i32;
    big as f32
}
