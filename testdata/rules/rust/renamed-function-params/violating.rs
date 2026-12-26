pub trait Shape {
    fn scale(&self, factor: f64) -> f64;
}

pub struct Circle(pub f64);

impl Shape for Circle {
    fn scale(&self, ratio: f64) -> f64 {
        self.0 * ratio
    }
}

pub struct Id(pub u32);

impl PartialEq for Id {
    fn eq(&self, rhs: &Self) -> bool {
        self.0 == rhs.0
    }
}
