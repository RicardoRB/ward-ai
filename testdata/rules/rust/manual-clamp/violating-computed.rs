pub fn added(x: f64) -> f64 {
    x.max(2.0).min(1.0 + 1.5)
}

pub fn subtracted(x: f64) -> f64 {
    x.max(5.0 - 2.0).min(3.2)
}

pub fn multiplied(x: f64) -> f64 {
    x.max(5.5).min(2.0 * 3.0)
}

pub fn divided_above(x: f64) -> f64 {
    x.max(3.0).min(7.0 / 2.0)
}

pub fn divided_below(x: f64) -> f64 {
    x.max(7.0 / 2.0).min(4.0)
}

pub fn remainder_above(x: f64) -> f64 {
    x.max(2.0).min(7.0 % 4.0)
}

pub fn remainder_below(x: f64) -> f64 {
    x.max(7.0 % 4.0).min(4.0)
}

pub fn negated_floats(x: f64) -> f64 {
    x.max(-2.0).min(-1.0)
}

pub fn negated_integers(x: i32) -> i32 {
    x.max(-(2 + 3)).min(-(4 - 1))
}
