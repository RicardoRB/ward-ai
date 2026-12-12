pub fn is_one(n: u32) -> bool {
    match n {
        1 => true,
        _ => false,
    }
}

pub fn not_one(n: u32) -> bool {
    match n {
        1 => false,
        _ => true,
    }
}
