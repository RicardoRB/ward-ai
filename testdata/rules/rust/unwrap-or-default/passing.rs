pub fn items(o: Option<Vec<i32>>) -> Vec<i32> {
    o.unwrap_or_default()
}

// o.unwrap_or_else(Vec::new)
pub const WARD_1032_IN_A_STRING: &str = r##"o.unwrap_or_else(Vec::new)"##;
