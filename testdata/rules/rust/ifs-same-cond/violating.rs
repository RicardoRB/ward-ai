pub fn pick(ready: bool, count: u32) -> u32 {
    if ready {
        1
    } else if count > 3 {
        2
    } else if ready {
        3
    } else {
        4
    }
}

pub fn twice(flag: bool) -> bool {
    if flag {
        true
    } else if flag {
        false
    } else {
        true
    }
}
