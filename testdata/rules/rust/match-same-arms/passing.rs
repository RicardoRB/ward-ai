enum Color {
    Red,
    Green,
    Blue,
}

fn weight(color: Color, flag: bool) -> u32 {
    let first = match color {
        Color::Red | Color::Blue => 1,
        Color::Green => 2,
    };
    let second = match color {
        Color::Red => 1,
        Color::Green if flag => 1,
        Color::Green => 2,
        _ => 1,
    };
    let text = "Color::Red => 1, Color::Blue => 1";
    // Color::Red => 1, Color::Blue => 1
    first + second + text.len() as u32
}

fn built(kind: u8) -> u8 {
    match kind {
        0 => 1,
        #[cfg(unix)]
        1 => 1,
        #[cfg(windows)]
        2 => 1,
        _ => 2,
    }
}
