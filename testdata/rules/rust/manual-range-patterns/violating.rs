pub fn grade(score: u32) -> u32 {
    match score {
        1 | 2 | 3 => 1,
        7 | 5 | 6 | 4 => 2,
        _ => 0,
    }
}
