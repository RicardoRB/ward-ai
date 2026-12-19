pub fn explicit(value: &Option<u8>) -> u8 {
    match *value {
        Some(number) => number,
        None => 0,
    }
}

pub fn reference_pattern(value: &Option<u8>) -> u8 {
    match value {
        &Some(number) => number,
        &None => 0,
    }
}

pub fn catch_all(value: &Option<u8>) -> u8 {
    match value {
        _ => 1,
    }
}

pub fn owned(value: Option<u8>) -> u8 {
    match value {
        Some(number) => number,
        None => 0,
    }
}

pub fn binding(value: &(u8, u8)) -> u8 {
    let pair = value;
    pair.0
}

pub fn parameter(&(left, _): &(u8, u8)) -> u8 {
    left
}

pub fn unknown(value: &Missing) -> u8 {
    match value {
        Some(number) => *number,
        None => 0,
    }
}

pub fn sum_explicit(pairs: &[(u8, u8)]) -> u8 {
    let mut total = 0;
    for &(left, right) in pairs {
        total += left + right;
    }
    total
}

pub fn count_owned(pairs: Vec<(u8, u8)>) -> u8 {
    let mut total = 0;
    for (left, right) in pairs {
        total += left + right;
    }
    total
}
