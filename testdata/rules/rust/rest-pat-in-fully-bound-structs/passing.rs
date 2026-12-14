pub struct Point {
    pub x: i32,
    pub y: i32,
}

pub fn first(p: Point) -> i32 {
    let Point { x, .. } = p;
    x
}

pub fn both(p: Point) -> i32 {
    let Point { x, y } = p;
    x + y
}

pub fn other(p: Unknown) -> i32 {
    let Unknown { x, y, .. } = p;
    x + y
}
