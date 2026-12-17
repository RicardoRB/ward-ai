struct Point {
    x: i32,
    y: i32,
    z: i32,
}

fn shift(zero: Point) -> Point {
    Point { x: 1, y: 1, z: 1, ..zero }
}

fn reordered(zero: Point) -> Point {
    Point { z: 3, x: 1, y: 2, ..zero }
}
