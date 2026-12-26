mod config;

use config::LIMIT;

mod limits {
    pub const MIN: i32 = -4;
    pub const MAX: i32 = 4;
}

const BASE: i32 = 4;
const DOUBLE: i32 = BASE * 2;
const THIRD: f64 = 1.0 / 3.0;
const ONE: f64 = 1.0;
static FLOOR: i32 = 1;
static SCALE: f32 = 2.5;

pub fn computed(x: i32) -> i32 {
    x.max(BASE).min(DOUBLE)
}

pub fn computed_in_place(x: i32) -> i32 {
    x.max(BASE - 1).min(2 * (BASE + 1))
}

pub fn float_constants(x: f64) -> f64 {
    x.max(THIRD).min(ONE)
}

pub fn statics(x: i32, y: f32) -> (i32, f32) {
    (x.max(FLOOR).min(9), y.min(SCALE).max(0.5))
}

pub fn imported(x: i32) -> i32 {
    x.max(limits::MIN).min(limits::MAX)
}

pub fn imported_from_another_file(x: i32) -> i32 {
    x.max(0).min(LIMIT)
}

pub fn library_constants(x: i64) -> i64 {
    x.max(-1).min(i64::MAX)
}
