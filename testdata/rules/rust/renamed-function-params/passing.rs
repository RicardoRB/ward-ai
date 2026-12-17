use std::str::FromStr;

pub trait Shape {
    fn scale(&self, factor: f64) -> f64;
    fn resize(&mut self, width: f64, height: f64);
}

pub struct Circle(pub f64);

impl Shape for Circle {
    fn scale(&self, factor: f64) -> f64 {
        self.0 * factor
    }

    fn resize(&mut self, _width: f64, _unused: f64) {}
}

pub struct Id(pub u32);

impl From<u32> for Id {
    fn from(number: u32) -> Self {
        Id(number)
    }
}

impl FromStr for Id {
    type Err = std::num::ParseIntError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Id(text.parse()?))
    }
}

impl Circle {
    pub fn grow(&mut self, amount: f64) {
        self.0 += amount;
    }
}

impl Unknown for Circle {
    fn scale(&self, anything: f64) -> f64 {
        anything
    }
}
