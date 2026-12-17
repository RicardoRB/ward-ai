#[derive(Clone, Copy, Default)]
struct Point {
    x: u8,
    y: u8,
}

fn change(origin: Point) -> Point {
    let text = "Point { ..origin }";
    // Point { ..origin }
    let _ = text;
    let moved = Point { x: 1, ..origin };
    let _ = Point { ..Point::default() };
    moved
}
