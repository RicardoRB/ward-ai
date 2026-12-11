pub struct P {
    pub a: i32,
}

pub fn make(a: i32) -> P {
    P { a }
}

// P { a: a }
pub const WARD_1032_IN_A_STRING: &str = r##"P { a: a }"##;
