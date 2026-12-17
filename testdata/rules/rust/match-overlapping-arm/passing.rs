fn bucket(n: u8, limit: u8) -> u8 {
    match n {
        0..=9 => 1,
        10..=19 => 2,
        20 => 3,
        21..30 => 4,
        30..40 => 5,
        x if x > limit => 6,
        _ => 0,
    }
}

// 0..=9 => 1, 5..=15 => 2 in a comment
const NOTE: &str = "0..=9 => 1, 5..=15 => 2";
