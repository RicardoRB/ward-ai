pub enum Shape {
    Point,
    Marker,
    Circle(u32),
    Square { side: u32 },
}

// enum Shape { Point {}, Marker() }
pub fn described() -> &'static str {
    "enum Shape { Point {}, Marker() }"
}
