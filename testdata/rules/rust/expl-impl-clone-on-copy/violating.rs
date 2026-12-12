#[derive(Copy)]
pub struct Point {
    x: u32,
}

impl Clone for Point {
    fn clone(&self) -> Self {
        *self
    }
}
