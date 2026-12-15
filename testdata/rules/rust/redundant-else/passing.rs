pub fn check(value: u32) -> u32 {
    if value > 3 {
        return 1;
    }
    println!("small");
    2
}

pub fn choose(value: u32) -> u32 {
    if value > 3 {
        return 1;
    } else if value > 1 {
        return 2;
    }
    3
}

pub fn tail(value: u32) -> u32 {
    if value > 3 {
        1
    } else {
        2
    }
}

pub fn assigned(value: u32) -> u32 {
    let result = if value > 3 {
        return 0;
    } else {
        5
    };
    result
}

pub fn chained(value: u32) -> u32 {
    if value > 5 {
        1
    } else if value > 3 {
        return 2;
    } else {
        3
    }
}

pub fn both_leave(value: u32) -> u32 {
    if value > 3 {
        return 1;
    } else {
        return 2;
    }
}

// if a { return 1; } else { go(); }
pub fn described() -> &'static str {
    "if a { return 1; } else { go(); }"
}

pub fn scan(text: &[char], quote: char) -> usize {
    let mut at = 0;
    while at < text.len() {
        if text[at] == '\\' {
            at += 2;
        } else if text[at] == quote {
            return at + 1;
        } else {
            at += 1;
        }
    }
    text.len()
}
