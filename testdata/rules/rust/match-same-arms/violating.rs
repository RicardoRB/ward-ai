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
