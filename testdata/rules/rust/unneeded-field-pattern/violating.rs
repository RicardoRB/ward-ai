pub struct Point {
    pub x: u32,
    pub y: u32,
}

pub fn x_of(p: Point) -> u32 {
    let Point { x, y: _ } = p;
    x
}
