struct Point {
    x: i32,
    y: i32,
    z: i32,
}

#[non_exhaustive]
pub struct Sealed {
    pub a: i32,
}

fn some(zero: Point) -> Point {
    Point { x: 1, y: 1, ..zero }
}

fn all(zero: Point) -> Point {
    Point { x: 1, y: 1, z: 1 }
}

fn sealed(base: Sealed) -> Sealed {
    Sealed { a: 1, ..base }
}
