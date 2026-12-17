pub fn leak(v: Vec<i32>) {
    drop(v)
}

pub fn keep_in_macro(v: Vec<i32>) {
    assert_eq!(1, drop(v));
}

// std::mem::forget(v)
pub const WARD_1032_IN_A_STRING: &str = r##"std::mem::forget(v)"##;
