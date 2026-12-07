pub fn leak(v: Vec<i32>) {
    std::mem::forget(v)
}

pub fn leak_in_macro(v: Vec<i32>) {
    assert_eq!(1, std::mem::forget(v));
}
