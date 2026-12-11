pub fn why(r: Result<i32, String>) -> String {
    r.expect_err("an error")
}

// r.err().expect("an error")
pub const WARD_1032_IN_A_STRING: &str = r##"r.err().expect("an error")"##;
