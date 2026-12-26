use std::alloc::Layout;
use std::num::NonZeroU32;

pub fn text(bytes: &[u8]) -> &str {
    unsafe { std::str::from_utf8(bytes).unwrap_unchecked() }
}

pub fn owned(bytes: Vec<u8>) -> String {
    unsafe { String::from_utf8(bytes).unwrap_unchecked() }
}

pub fn letter(code: u32) -> char {
    unsafe { char::from_u32(code).unwrap_unchecked() }
}

pub fn layout(size: usize) -> Layout {
    unsafe { Layout::from_size_align(size, 8).unwrap_unchecked() }
}

pub fn count(n: u32) -> NonZeroU32 {
    unsafe { NonZeroU32::new(n).unwrap_unchecked() }
}

pub fn turbofish(n: u32) -> std::num::NonZero<u32> {
    unsafe { std::num::NonZero::<u32>::new(n).unwrap_unchecked() }
}

pub fn turbofish_short(n: u8) -> std::num::NonZero<u8> {
    unsafe { NonZero::<u8>::new(n).unwrap_unchecked() }
}
