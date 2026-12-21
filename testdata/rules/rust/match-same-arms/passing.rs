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

use std::net::IpAddr;

fn loopback(addr: IpAddr) -> bool {
    match addr {
        IpAddr::V4(a) => a.is_loopback(),
        IpAddr::V6(a) => a.is_loopback(),
    }
}

fn outcome(result: Result<String, Vec<u8>>) -> usize {
    match result {
        Ok(value) => value.len(),
        Err(value) => value.len(),
    }
}

enum Number {
    Small(u8),
    Wide(u64),
    Text(String),
    Pair { left: u16, right: i64 },
}

fn length(number: Number) -> usize {
    match number {
        Number::Small(n) => std::mem::size_of_val(&n),
        Number::Wide(n) => std::mem::size_of_val(&n),
        Number::Text(n) => std::mem::size_of_val(&n),
        Number::Pair { left: n, .. } => std::mem::size_of_val(&n),
        Number::Pair { right: n, .. } => std::mem::size_of_val(&n),
    }
}

fn unknown_library_enums(first: Option<u8>, second: Option<String>) -> usize {
    let a = match first {
        Some(x) => x.to_string().len(),
        None => 0,
    };
    let b = match second {
        Some(x) => x.len(),
        None => 0,
    };
    a + b
}

fn path_in_the_arm(kind: Kind, other: Foo) -> u8 {
    match other {
        Foo::A(x) => size(x),
        Foo::B(x) => size(x),
    }
}
