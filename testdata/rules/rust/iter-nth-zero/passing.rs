pub fn head(v: &[i32]) -> Option<i32> {
    let mut it = v.iter();
    it.next().copied()
}

// it.nth(0).copied()
pub const WARD_1032_IN_A_STRING: &str = r##"it.nth(0).copied()"##;
