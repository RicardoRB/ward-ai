pub struct Point {
    pub x: i32,
    pub y: i32,
}

pub fn first(p: Point) -> i32 {
    let Point { x, .. } = p;
    x
}
