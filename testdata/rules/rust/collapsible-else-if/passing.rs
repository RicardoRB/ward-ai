pub fn grade(score: u32, bonus: bool) -> u32 {
    if score > 90 {
        1
    } else if bonus {
        2
    } else {
        3
    }
}

pub fn with_work(score: u32, bonus: bool) -> u32 {
    if score > 90 {
        1
    } else {
        println!("low");
        if bonus {
            2
        } else {
            3
        }
    }
}

pub fn plain_else(ok: bool) -> u32 {
    if ok {
        1
    } else {
        2
    }
}

// if a { 1 } else { if b { 2 } else { 3 } }
pub fn described() -> &'static str {
    "if a { 1 } else { if b { 2 } else { 3 } }"
}
