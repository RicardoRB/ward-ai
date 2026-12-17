pub fn grab(o: &mut Option<i32>) -> Option<i32> {
    o.take()
}

// std::mem::replace(o, None)
pub const WARD_1032_IN_A_STRING: &str = r##"std::mem::replace(o, None)"##;
