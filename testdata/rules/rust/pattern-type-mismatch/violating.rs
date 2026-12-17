pub fn first(value: &Option<u8>) -> u8 {
    match value {
        Some(number) => *number,
        None => 0,
    }
}

pub fn pair(value: &(u8, u8)) -> u8 {
    let (left, _) = value;
    *left
}

pub fn maybe(value: &Option<u8>) -> u8 {
    if let Some(number) = value {
        *number
    } else {
        0
    }
}

pub fn sum_pairs(pairs: &[(u8, u8)]) -> u8 {
    let mut total = 0;
    for (left, right) in pairs {
        total += *left + *right;
    }
    total
}
