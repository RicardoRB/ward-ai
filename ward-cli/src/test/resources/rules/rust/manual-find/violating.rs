pub fn first(v: &[i32]) -> Option<&i32> {
    for x in v {
        if *x > 3 {
            return Some(x);
        }
    }
    None
}
