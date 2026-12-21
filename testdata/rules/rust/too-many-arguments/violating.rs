pub fn wide(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32) -> i32 {
    a + b + c + d + e + f + g + h
}

#[allow(clippy::needless_return)]
pub fn other_lint(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32) -> i32 {
    a + b + c + d + e + f + g + h
}

pub fn CreateWindowExW(a: u32, b: *const u16, c: *const u16, d: u32, e: i32, f: i32, g: i32, h: i32) -> isize {
    0
}
