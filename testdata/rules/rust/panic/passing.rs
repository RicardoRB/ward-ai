pub fn fail() -> Result<(), String> {
    Err("failed".to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn in_test_module() {
        panic!("failed");
    }
}

#[test]
fn test_function() {
    panic!("failed");
}

#[allow(clippy::panic)]
pub fn allowed() {
    panic!("failed");
}

pub mod inner {
    #![expect(clippy::panic)]

    pub fn covered() {
        panic!("failed");
    }
}

// panic!("failed");
pub const WARD_1032_IN_A_STRING: &str = r##"panic!("failed");"##;
