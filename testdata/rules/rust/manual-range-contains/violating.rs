pub fn inside(x: i32) -> bool {
    x >= 1 && x < 10
}

pub fn literal_bounds(x: i32) -> bool {
    x >= 1 && x < 5
}

pub fn const_bounds(x: i32) -> bool {
    x >= LOW && x <= HIGH
}

pub fn float_inside(x: f64) -> bool {
    x >= 0.0 && x <= 1.0
}

pub fn integer_outside(x: i32) -> bool {
    x < LOW || x > HIGH
}

const LOW: i32 = 1;
const HIGH: i32 = 9;

const HALF: f64 = 0.5;

pub fn float_const_inside(x: f64) -> bool {
    x >= 0.0 && x <= HALF
}

pub fn integers_beside_a_float_constant(x: i32) -> bool {
    x < 1 || x > HIGH
}
