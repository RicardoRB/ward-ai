mod config;

use config::LIMIT;

const BASE: i32 = 4;
const DOUBLE: i32 = BASE * 2;
const NOT_A_NUMBER: f64 = f64::NAN;
const ONE: f64 = 1.0;
static HIGH: i32 = 0;
static mut CEILING: i32 = 9;

pub trait Bounded {
    const LOW: i32 = 0;
    const UPPER: i32 = 10;

    fn bounded(x: i32) -> i32 {
        x.max(Self::LOW).min(Self::UPPER)
    }
}

pub fn crossed(x: i32) -> i32 {
    x.max(DOUBLE).min(BASE)
}

pub fn crossed_statics(x: i32) -> i32 {
    x.max(1).min(HIGH)
}

pub fn crossed_import(x: i32) -> i32 {
    x.max(LIMIT).min(BASE)
}

pub fn nan_bound(x: f64) -> f64 {
    x.max(NOT_A_NUMBER).min(ONE)
}

pub fn mutable_static(x: i32) -> i32 {
    // SAFETY: nothing writes it in this fixture.
    unsafe { x.max(0).min(CEILING) }
}

pub fn runtime_bounds(x: i32, middle: i32) -> i32 {
    let low = middle - 1;
    x.max(low).min(middle + 1)
}

const fn chosen() -> i32 {
    3
}

pub fn called_bound(x: i32) -> i32 {
    x.max(0).min(chosen())
}

pub struct Sized<const N: i32>;

impl<const N: i32> Sized<N> {
    const HALF: i32 = N / 2;

    pub fn generic_bound(x: i32) -> i32 {
        x.max(0).min(Self::HALF)
    }
}
