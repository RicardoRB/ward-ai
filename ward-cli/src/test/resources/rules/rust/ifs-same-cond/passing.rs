pub fn calls(v: &mut Vec<i32>) {
    if v.pop() == Some(1) {
        one();
    } else if v.pop() == Some(1) {
        two();
    }
}

pub fn lets(o: Option<i32>) {
    if let Some(x) = o {
        one();
    } else if let Some(x) = o {
        two();
    }
}

pub fn different(a: i32, b: i32) {
    if a == b {
        one();
    } else if a != b {
        two();
    }
}

pub fn separate(a: i32, b: i32) {
    if a == b {
        one();
    }
    if a == b {
        two();
    }
}

pub fn nested(a: i32) {
    if a == 1 {
        if a == 1 {
            one();
        }
    } else if a == 2 {
        two();
    }
}

pub fn macros(a: i32) {
    if check!(a) {
        one();
    } else if check!(a) {
        two();
    }
}
