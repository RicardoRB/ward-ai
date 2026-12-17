use std::ops::{AddAssign, MulAssign, SubAssign};

struct Money(i64);

impl AddAssign for Money {
    fn add_assign(&mut self, other: Money) {
        self.0 -= other.0;
    }
}

impl SubAssign for Money {
    fn sub_assign(&mut self, other: Money) {
        self.0 = self.0 + other.0;
    }
}

impl MulAssign<i64> for Money {
    fn mul_assign(&mut self, factor: i64) {
        self.0 /= factor;
    }
}
