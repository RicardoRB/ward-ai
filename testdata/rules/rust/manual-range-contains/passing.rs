pub fn inside(x: i32) -> bool {
    (1..10).contains(&x)
}

pub fn variable_bounds(x: i32, lo: i32, hi: i32) -> bool {
    x >= lo && x < hi
}

pub fn outside_variable_bounds(x: i32, lo: i32, hi: i32) -> bool {
    x < lo || x >= hi
}

pub fn mixed_bounds(x: i32, hi: i32) -> bool {
    x >= 1 && x < hi
}

// x >= 1 && x < 10
pub const WARD_1032_IN_A_STRING: &str = r##"x >= 1 && x < 10"##;

const BOTTOM: f64 = 0.0;
const TOP: f64 = 1.0;

pub fn float_outside(x: f64) -> bool {
    x < 0.0 || x > 1.0
}

pub fn negative_float_outside(x: f64) -> bool {
    x < -1.0 || x >= 1.0
}

pub fn named_float_outside(x: f64) -> bool {
    x < BOTTOM || x > TOP
}

pub fn widest_float_outside(x: f32) -> bool {
    x < f32::MIN || x > f32::MAX
}

pub fn outside_a_float_limit(x: f64) -> bool {
    x < 0.5 || x > ratio::LIMIT
}

pub const fn inside_in_a_constant(x: i32) -> bool {
    x >= 1 && x < 10
}
