pub fn not_diverging(o: Option<i32>) -> i32 {
    let v = match o {
        Some(v) => v,
        None => 0,
    };
    v
}

pub fn changed(o: Option<i32>) -> i32 {
    let v = match o {
        Some(v) => v + 1,
        None => return 0,
    };
    v
}
