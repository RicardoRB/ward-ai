use std::ops::{AddAssign, SubAssign};

struct Money(i64);

impl AddAssign for Money {
    fn add_assign(&mut self, other: Money) {
        self.0 += other.0;
    }
}

impl SubAssign for Money {
    fn sub_assign(&mut self, other: Money) {
        self.0 = self.0 - other.0;
    }
}

impl Money {
    fn shrink(&mut self, other: Money) {
        self.0 -= other.0;
    }
}

fn show() -> &'static str {
    // self.0 -= other.0 in an AddAssign impl
    "self.0 -= other.0"
}
