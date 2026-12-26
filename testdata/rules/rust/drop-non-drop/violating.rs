struct Plain {
    count: u32,
}

pub fn run(plain: Plain) {
    drop(plain);
    std::mem::drop(Plain { count: 1 });
}

struct Outer {
    inner: Plain,
}

enum Shape {
    Dot,
    Line(u32),
}

pub fn more(outer: Outer, shape: Shape) {
    drop(outer);
    drop(shape);
}
