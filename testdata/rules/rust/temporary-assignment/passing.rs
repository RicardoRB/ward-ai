struct Point {
    x: i32,
}

fn kept() -> Point {
    let mut point = Point { x: 1 };
    point.x = 2;
    point
}

fn field_of_call(point: &mut Point) {
    make().x;
    point.x = 3;
}

fn make() -> Point {
    Point { x: 1 }
}

fn text() -> &'static str {
    "Point { x: 1 }.x = 2;"
}
// Point { x: 1 }.x = 2;
