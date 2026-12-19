use std::cmp::Ordering;

enum Mode {
    Read,
    Write,
    Append,
}

fn label(mode: Mode) -> u8 {
    match mode {
        Mode::Read => 1,
        Mode::Write => 2,
        _ => 3,
    }
}

fn flag(mode: &Mode) -> bool {
    match mode {
        Mode::Read | Mode::Write => true,
        _ => false,
    }
}

fn order(left: u8, right: u8) -> u8 {
    match left.cmp(&right) {
        Ordering::Less => 1,
        Ordering::Equal => 2,
        _ => 3,
    }
}
