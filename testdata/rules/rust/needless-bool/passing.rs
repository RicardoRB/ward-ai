pub fn pick(c: bool) -> bool {
    c
}

pub fn calls(c: bool, a: fn() -> bool, b: fn() -> bool) -> bool {
    if c { a() } else { b() }
}

pub fn mixed(c: bool) -> bool {
    if c { return true; } else { false }
}

pub fn one_literal(c: bool, b: fn() -> bool) -> bool {
    if c { true } else { b() }
}

// if c { true } else { false }
pub const WARD_1032_IN_A_STRING: &str = r##"if c { true } else { false }"##;
