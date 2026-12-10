pub fn leak(v: Vec<i32>) {
    drop(v)
}

pub fn keep_in_macro(v: Vec<i32>) {
    assert_eq!(1, drop(v));
}
