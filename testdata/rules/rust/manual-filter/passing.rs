pub fn big(value: Option<u32>) -> Option<u32> {
    value.filter(|number| *number > 10)
}

pub fn changed(value: Option<u32>) -> Option<u32> {
    match value {
        Some(number) => if number > 10 { Some(number + 1) } else { None },
        None => None,
    }
}

pub fn text() -> &'static str {
    // match o { Some(x) => if c { Some(x) } else { None }, None => None }
    "match o { Some(x) => if c { Some(x) } else { None }, None => None }"
}
