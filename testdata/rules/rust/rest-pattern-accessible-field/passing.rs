pub struct Point {
    pub x: i32,
    y: i32,
}

pub fn first(p: Point) -> i32 {
    let Point { x, .. } = p;
    x
}

pub fn named(p: Point) -> i32 {
    let Point { x, y: _ } = p;
    x
}
