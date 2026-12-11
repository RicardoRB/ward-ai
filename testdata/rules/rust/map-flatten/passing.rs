pub fn all(v: &[i32]) -> Vec<i32> {
    v.iter().flat_map(|x| Some(*x)).collect()
}

// v.iter().map(|x| Some(*x)).flatten().collect()
pub const WARD_1032_IN_A_STRING: &str = r##"v.iter().map(|x| Some(*x)).flatten().collect()"##;
