pub fn grab(v: &mut Vec<i32>) -> Vec<i32> {
    std::mem::take(v)
}

// std::mem::replace(v, Vec::new())
pub const WARD_1032_IN_A_STRING: &str = r##"std::mem::replace(v, Vec::new())"##;
