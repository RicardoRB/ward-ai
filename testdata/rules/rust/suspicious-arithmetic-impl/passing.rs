use std::ops::{Add, Mul, Sub};

struct Money(i64);

impl Add for Money {
    fn add(self, other: Money) -> Money {
        Money(self.0 + other.0)
    }
}

impl Sub for Money {
    fn sub(self, other: Money) -> Money {
        Money(self.0 - other.0)
    }
}

impl Mul for Money {
    type Output = i64;
    fn mul(self, other: Money) -> i64 {
        self.0 * other.0 + 1
    }
}

impl Money {
    fn gap(&self, other: &Money) -> i64 {
        self.0 - other.0
    }
}

fn show() -> &'static str {
    // Money(self.0 - other.0) in an Add impl
    "Money(self.0 - other.0)"
}
