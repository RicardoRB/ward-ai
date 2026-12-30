pub fn read(o: Option<i32>) -> i32 {
    o.unwrap_or(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn in_test_module() {
        let n: u32 = "7".parse().unwrap();
    }
}

#[test]
fn test_function() {
    let n: u32 = "7".parse().unwrap();
}

#[allow(clippy::unwrap_used)]
pub fn allowed() {
    let n: u32 = "7".parse().unwrap();
}

pub mod inner {
    #![expect(clippy::unwrap_used)]

    pub fn covered() {
        let n: u32 = "7".parse().unwrap();
    }
}

// o.unwrap()
pub const WARD_1032_IN_A_STRING: &str = r##"o.unwrap()"##;

pub const LIMIT: u32 = Some(1).unwrap();
pub static NAME: u8 = Some(1).unwrap();

pub const fn first(value: Option<u8>) -> u8 {
    value.unwrap()
}

pub fn block() -> u8 {
    const { Some(1).unwrap() }
}
