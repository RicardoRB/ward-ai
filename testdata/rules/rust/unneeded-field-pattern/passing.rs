pub struct Point {
    pub x: u32,
    pub y: u32,
}

pub fn x_of(p: Point) -> u32 {
    let Point { x, .. } = p;
    x
}

pub fn y_of(p: Point) -> u32 {
    let Point { y: other, .. } = p;
    other
}

// let Point { x, y: _ } = p;
pub fn described() -> &'static str {
    "let Point { x, y: _ } = p;"
}
