pub fn second(s: &str) -> Option<u8> {
    s.as_bytes().get(1).copied()
}

// s.bytes().nth(1)
pub const WARD_1032_IN_A_STRING: &str = r##"s.bytes().nth(1)"##;
