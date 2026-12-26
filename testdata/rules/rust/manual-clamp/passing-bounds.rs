pub fn crossed(x: i32) -> i32 {
    x.min(0).max(10)
}

pub fn crossed_floats(x: f64) -> f64 {
    x.max(1.0).min(0.0)
}

pub fn open(x: i32, low: i32, high: i32) -> i32 {
    x.max(low).min(high)
}

pub fn half(x: i32, high: i32) -> i32 {
    x.max(0).min(high)
}

pub fn same_side(x: i32) -> i32 {
    x.max(1).max(10)
}

const LOW: i32 = 10;
const HIGH: i32 = 0;
const FLOOR: f64 = 0.0;
const CEILING: f64 = 1.0;
const COMPUTED: i32 = 2 * 3;

pub fn constants_crossed(x: i32) -> i32 {
    x.max(LOW).min(HIGH)
}

pub fn float_constants(x: f64) -> f64 {
    x.max(CEILING).min(FLOOR)
}

pub fn computed_or_imported(x: i32) -> i32 {
    x.max(COMPUTED).min(HIGH).max(limits::MIN).min(limits::MAX)
}

pub mod shadowed {
    use crate::limits::HIGH;

    pub fn imported(x: i32) -> i32 {
        x.max(0).min(HIGH)
    }
}

pub mod apart {
    pub fn not_in_scope(x: i32) -> i32 {
        x.max(0).min(LOW)
    }
}
