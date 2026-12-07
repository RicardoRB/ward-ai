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
