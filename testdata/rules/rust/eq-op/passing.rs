pub fn differ(x: i32, y: i32) -> bool {
    let a = x == y;
    let b = y - x;
    a && b == 0
}

// let a = x == x;
pub const WARD_1032_IN_A_STRING: &str = r##"let a = x == x;"##;
