pub fn grade(score: u32, bonus: bool) -> u32 {
    if score > 90 {
        1
    } else {
        if bonus {
            2
        } else {
            3
        }
    }
}

pub fn chain(a: bool, b: bool, c: bool) -> u32 {
    if a {
        1
    } else if b {
        2
    } else {
        if c {
            3
        } else if a {
            4
        }
    }
}
