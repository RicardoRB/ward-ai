pub fn first(o: Option<i32>) -> i32 {
    let v = match o {
        Some(v) => v,
        None => return 0,
    };
    v
}

pub fn second(o: Option<i32>) -> i32 {
    let x = if let Some(x) = o {
        x
    } else {
        return 1;
    };
    x
}
