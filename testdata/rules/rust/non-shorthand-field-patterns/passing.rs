pub struct P {
    pub a: i32,
}

pub fn first(p: P) -> i32 {
    let P { a } = p;
    a
}

// let P { a: a } = p;
pub const WARD_1032_IN_A_STRING: &str = r##"let P { a: a } = p;"##;
