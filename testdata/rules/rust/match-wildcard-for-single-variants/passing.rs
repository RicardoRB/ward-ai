enum Mode {
    Read,
    Write,
    Append,
}

enum Shape {
    Dot(u8),
    Line(u8, u8),
    Fill,
}

fn two_left(mode: Mode) -> u8 {
    match mode {
        Mode::Read => 1,
        _ => 3,
    }
}

fn guarded(mode: Mode, wanted: bool) -> u8 {
    match mode {
        Mode::Read if wanted => 1,
        Mode::Write => 2,
        _ => 3,
    }
}

fn partly(shape: Shape) -> u8 {
    match shape {
        Shape::Dot(1) => 1,
        Shape::Line(..) => 2,
        _ => 3,
    }
}

fn option(value: Option<u8>) -> u8 {
    match value {
        Some(count) => count,
        _ => 0,
    }
}

fn named(mode: Mode) -> u8 {
    match mode {
        Mode::Read => 1,
        Mode::Write => 2,
        Mode::Append => 3,
    }
}

fn number(value: u8) -> u8 {
    match value {
        1 => 1,
        _ => 0,
    }
}

fn check(mode: Mode) -> bool {
    matches!(mode, Mode::Read)
}
