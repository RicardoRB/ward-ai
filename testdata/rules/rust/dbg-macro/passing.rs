pub fn show(x: i32) -> i32 {
    x
}

#[cfg(test)]
mod tests {
    #[test]
    fn in_test_module() {
        dbg!(1);
    }
}

#[test]
fn test_function() {
    dbg!(1);
}

#[allow(clippy::dbg_macro)]
pub fn allowed() {
    dbg!(1);
}

pub mod inner {
    #![expect(clippy::dbg_macro)]

    pub fn covered() {
        dbg!(1);
    }
}

// dbg!(x)
pub const WARD_1032_IN_A_STRING: &str = r##"dbg!(x)"##;
