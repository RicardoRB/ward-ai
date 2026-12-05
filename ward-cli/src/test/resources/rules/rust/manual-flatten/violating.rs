pub fn first(v: &[Option<i32>]) -> i32 {
    let mut s = 0;
    for x in v {
        if let Some(y) = x {
            s += y;
        }
    }
    s
}
