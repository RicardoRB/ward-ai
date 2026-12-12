pub fn pick(ready: bool, count: u32) -> u32 {
    if ready {
        1
    } else if count > 3 {
        2
    } else if !ready {
        3
    } else {
        4
    }
}

pub fn nested(ready: bool, other: bool) -> u32 {
    if ready {
        if other {
            1
        } else if ready {
            2
        } else {
            3
        }
    } else {
        4
    }
}

pub fn calls(mut items: Vec<u8>) -> u8 {
    if items.pop() == Some(1) {
        1
    } else if items.pop() == Some(1) {
        2
    } else {
        3
    }
}

pub fn separate(a: bool) -> u8 {
    if a {
        return 1;
    }
    if a {
        return 2;
    }
    3
}

// if ready { } else if ready { }
pub fn described() -> &'static str {
    "if ready { 1 } else if ready { 2 }"
}
