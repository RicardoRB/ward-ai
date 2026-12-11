pub enum Shape {
    Point,
    Marker,
    Circle(u32),
    Square { side: u32 },
}
