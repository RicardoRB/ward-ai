pub fn grade(score: u32) -> u32 {
    let text = "1 | 2 | 3";
    // 1 | 2 | 3
    let _ = text;
    match score {
        1 | 2 => 1,
        1 | 3 | 5 => 2,
        4..=9 => 3,
        _ => 0,
    }
}
