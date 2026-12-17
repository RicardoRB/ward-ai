pub fn has_big(v: &[i32]) -> bool {
    v.iter().any(|x| *x > 1)
}

// v.iter().find(|x| **x > 1).is_some()
pub const WARD_1032_IN_A_STRING: &str = r##"v.iter().find(|x| **x > 1).is_some()"##;
