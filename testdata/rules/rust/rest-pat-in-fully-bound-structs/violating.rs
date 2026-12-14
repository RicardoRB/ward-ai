pub struct Point {
    pub x: i32,
    pub y: i32,
}

pub fn sum(p: Point) -> i32 {
    let Point { x, y, .. } = p;
    x + y
}
