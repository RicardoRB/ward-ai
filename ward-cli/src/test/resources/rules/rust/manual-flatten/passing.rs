pub fn with_else(v: &[Option<i32>]) -> i32 {
    let mut s = 0;
    for x in v {
        if let Some(y) = x {
            s += y;
        } else {
            s -= 1;
        }
    }
    s
}

pub fn more_statements(v: &[Option<i32>]) -> i32 {
    let mut s = 0;
    for x in v {
        s += 1;
        if let Some(y) = x {
            s += y;
        }
    }
    s
}
