enum Color {
    Red,
    Green,
    Blue,
    Plain(u8),
    Other(u8),
}

fn weight(color: Color) -> u32 {
    match color {
        Color::Red => 1,
        Color::Green => 2,
        Color::Blue => 1,
        Color::Plain(n) => n as u32,
        Color::Other(n) => n as u32,
    }
}

enum Shape {
    Circle { radius: u32 },
    Square { side: u32 },
    Wide(u64, u32),
    Tall(u64, u32),
}

fn measure(shape: Shape) -> u32 {
    match shape {
        Shape::Circle { radius } => radius * 2,
        Shape::Square { side: radius } => radius * 2,
        Shape::Wide(_, n) => n,
        Shape::Tall(_, n) => n,
    }
}
