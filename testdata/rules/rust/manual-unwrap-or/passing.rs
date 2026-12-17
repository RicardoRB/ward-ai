pub fn level(value: Option<u32>) -> u32 {
    value.unwrap_or(7)
}

pub fn stop(value: Option<u32>) -> u32 {
    match value {
        Some(v) => v,
        None => return 0,
    }
}

pub fn computed(value: Option<u32>) -> u32 {
    match value {
        Some(v) => v,
        None => compute(),
    }
}

pub fn zero(value: Option<u32>) -> u32 {
    match value {
        Some(v) => v,
        None => 0,
    }
}

fn compute() -> u32 {
    3
}

// match v { Some(x) => x, None => 7 }
pub fn described() -> &'static str {
    "match v { Some(x) => x, None => 7 }"
}
