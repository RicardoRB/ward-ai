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
