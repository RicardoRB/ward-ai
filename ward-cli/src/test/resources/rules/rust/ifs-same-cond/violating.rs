pub fn pick(a: i32, b: i32) -> i32 {
    if a == b {
        1
    } else if a > 3 {
        2
    } else if a == b {
        3
    } else {
        4
    }
}

pub fn spacing(x: bool, y: bool) {
    if x && !y {
        one();
    } else if x&&!y {
        two();
    }
}

pub fn third(a: i32) {
    if a < 1 {
        one();
    } else if a < 2 {
        two();
    } else if a < 3 {
        three();
    } else if a < 2 {
        four();
    }
}
