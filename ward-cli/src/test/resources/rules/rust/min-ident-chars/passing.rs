pub fn ab(x: u32, i: u32, j: u32, n: u32, y: u32, z: u32, w: u32) -> u32 {
    x + i + j + n + y + z + w
}

pub struct Point {
    pub gh: u32,
}

pub fn generic<T, const N: usize>(value: T) -> usize {
    let _ = value;
    N
}

pub fn labels<'a>(text: &'a str) -> &'a str {
    'l: loop {
        break 'l;
    }
    text
}

pub trait Shape {
    fn area(&self, side: u32) -> u32;
}

impl Shape for Point {
    fn area(&self, side: u32) -> u32 {
        side
    }
}

pub fn _z(_: u32) {}
