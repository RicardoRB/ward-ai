#[derive(Clone, Copy)]
struct Point {
    x: u8,
    y: u8,
}

fn copy(origin: Point) -> Point {
    Point { ..origin }
}
