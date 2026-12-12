pub fn read(o: Option<i32>, n: i32) -> i32 {
    o.unwrap_or_else(|| panic!("missing {}", n))
}

// o.expect(&format!("missing {}", n))
pub const WARD_1032_IN_A_STRING: &str = r##"o.expect(&format!("missing {}", n))"##;
