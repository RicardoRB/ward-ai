pub fn bump(o: Option<i32>) -> Option<i32> {
    o.and_then(|x| Some(x + 1))
}

// o.map_or(None, |x| Some(x + 1))
pub const WARD_1032_IN_A_STRING: &str = r##"o.map_or(None, |x| Some(x + 1))"##;
