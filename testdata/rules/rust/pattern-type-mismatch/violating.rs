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
