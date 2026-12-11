pub fn gap(a: u32, b: u32) -> u32 {
    if a > b { a - b } else { b - a }
}

pub fn gap_back(a: u32, b: u32) -> u32 {
    if a < b { b - a } else { a - b }
}
