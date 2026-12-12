pub fn first_big(v: &[i32]) -> Option<&i32> {
    v.iter().find(|x| **x > 1)
}

// v.iter().filter(|x| **x > 1).next()
pub const WARD_1032_IN_A_STRING: &str = r##"v.iter().filter(|x| **x > 1).next()"##;
