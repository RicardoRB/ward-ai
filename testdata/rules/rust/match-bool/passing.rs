fn describe(flag: Option<bool>) -> &'static str {
    match flag {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    }
}

fn number(n: u32) -> &'static str {
    match n {
        0 => "zero",
        _ => "other",
    }
}

fn text() -> &'static str {
    "match x { true => 1, false => 2 }"
}
// match x { true => 1, false => 2 }
