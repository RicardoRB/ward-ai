pub fn read(o: Option<i32>) -> i32 {
    o.unwrap_or(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn in_test_module() {
        let n: u32 = "7".parse().expect("a number");
    }
}

#[test]
fn test_function() {
    let n: u32 = "7".parse().expect("a number");
}

#[allow(clippy::expect_used)]
pub fn allowed() {
    let n: u32 = "7".parse().expect("a number");
}

pub mod inner {
    #![expect(clippy::expect_used)]

    pub fn covered() {
        let n: u32 = "7".parse().expect("a number");
    }
}

// o.expect("a value")
pub const WARD_1032_IN_A_STRING: &str = r##"o.expect("a value")"##;

pub const LIMIT: u32 = Some(1).expect("one");
pub static NAME: u8 = Some(1).expect("one");

pub fn block() -> u8 {
    const { Some(1).expect("one") }
}

const FIXED: u8 = Some(1).expect("set");
static KEPT: u8 = Some(1).expect("set");
