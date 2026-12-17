pub struct Point {
    x: u32,
    y: u32,
}

pub fn build(x: u32, y: u32) -> Point {
    let text = "Point { y, x }";
    // Point { y, x }
    let _ = text;
    let a = Point { x, y };
    let b = Point { y: y + 1, x: x + 1 };
    Point { x: a.x + b.x, ..b }
}
