#![forbid(unsafe_code)]

pub fn read(p: *const u8) -> u8 {
    unsafe { *p }
}
