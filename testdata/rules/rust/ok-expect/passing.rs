pub fn read(r: Result<i32, String>) -> i32 {
    r.expect("a number")
}

// r.ok().expect("a number")
pub const WARD_1032_IN_A_STRING: &str = r##"r.ok().expect("a number")"##;
