pub fn narrow(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) -> i32 {
    a + b + c + d + e + f + g
}

#[allow(clippy::too_many_arguments)]
pub fn allowed(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32) -> i32 {
    a + b + c + d + e + f + g + h
}

#[expect(clippy::too_many_arguments, reason = "mirrors the wire format")]
pub fn expected(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32) -> i32 {
    a + b + c + d + e + f + g + h
}

pub struct Builder;

#[allow(clippy::too_many_arguments)]
impl Builder {
    pub fn build(&self, a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32) -> i32 {
        a + b + c + d + e + f + g + h
    }
}

pub fn outer(a: u8, b: u8) -> u8 {
    fn helper(c: u8, d: u8, e: u8, f: u8, g: u8, h: u8) -> u8 {
        c + d + e + f + g + h
    }
    helper(a, b, 0, 0, 0, 0)
}
