pub fn run(c: bool, n: &mut i32) {
    if c {
        *n += 1;
    }
}

// if c {}
pub const WARD_1032_IN_A_STRING: &str = r##"if c {}"##;
