pub fn ints(x: i32) -> i32 {
    x.max(-5).min(5)
}

pub fn floats(x: f64) -> f64 {
    x.min(1.0).max(0.0)
}

pub fn same(x: u8) -> u8 {
    x.min(4u8).max(4)
}

const LOW: i32 = -5;
const HIGH: i32 = 5;

pub fn constants(x: i32) -> i32 {
    x.max(LOW).min(HIGH)
}

pub struct Limits;

impl Limits {
    const FLOOR: u8 = 1;

    pub fn associated(x: u8) -> u8 {
        x.min(9).max(Self::FLOOR)
    }
}

pub mod inner {
    use super::*;

    pub fn imported_from_the_parent(x: i32) -> i32 {
        const CEILING: i32 = 100;
        x.min(CEILING).max(LOW)
    }
}
