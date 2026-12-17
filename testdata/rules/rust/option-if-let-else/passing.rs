pub fn width(value: Option<u32>) -> u32 {
    value.map_or(0, |inner| inner + 1)
}

pub fn early(value: Option<u32>) -> u32 {
    if let Some(inner) = value {
        inner + 1
    } else {
        return 0;
    }
}

pub fn chained(value: Option<u32>, other: Option<u32>) -> u32 {
    if let Some(inner) = value {
        inner
    } else if let Some(inner) = other {
        inner
    } else {
        0
    }
}

pub fn without_else(value: Option<u32>) -> u32 {
    if let Some(inner) = value {
        return inner;
    }
    0
}

pub fn text() -> &'static str {
    // if let Some(x) = o { x } else { 0 }
    "if let Some(x) = o { x } else { 0 }"
}
