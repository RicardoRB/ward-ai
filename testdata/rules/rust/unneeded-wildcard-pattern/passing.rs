pub fn first(t: (u32, u32, u32)) -> u32 {
    let (a, ..) = t;
    a
}

pub fn middle(t: (u32, u32, u32)) -> u32 {
    let (a, _, c) = t;
    a + c
}

// let (a, _, ..) = t;
pub fn described() -> &'static str {
    "let (a, _, ..) = t;"
}
