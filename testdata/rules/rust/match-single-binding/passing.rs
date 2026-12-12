pub fn show(value: u32) {
    let v = value;
    println!("{v}");
}

pub fn two(value: u32) -> u32 {
    match value {
        0 => 1,
        other => other,
    }
}

pub fn constant(value: u32) -> u32 {
    const LIMIT: u32 = 3;
    match value {
        LIMIT => 1,
        _ => 2,
    }
}

// match value { v => use_it(v) }
pub fn described() -> &'static str {
    "match value { v => use_it(v) }"
}
