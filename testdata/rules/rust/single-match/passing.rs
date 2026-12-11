pub fn show(value: Option<u32>) {
    if let Some(v) = value {
        println!("{v}");
    }
}

pub fn two(value: Option<u32>) -> u32 {
    match value {
        Some(v) => v,
        _ => 0,
    }
}

pub fn guarded(value: Option<u32>) {
    match value {
        Some(v) if v > 3 => println!("{v}"),
        _ => (),
    }
}

pub fn three(value: u32) {
    match value {
        0 => println!("zero"),
        1 => println!("one"),
        _ => (),
    }
}

// match v { Some(x) => go(x), _ => () }
pub fn described() -> &'static str {
    "match v { Some(x) => go(x), _ => () }"
}
