trait Shape {
    fn area(&self) -> f64;

    #[inline]
    fn double(&self) -> f64 {
        self.area() * 2.0
    }
}

#[inline]
fn free() {}

fn text() -> &'static str {
    "#[inline] fn area(&self) -> f64;"
}
// #[inline] fn area(&self) -> f64;
