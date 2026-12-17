use std::alloc::Layout;
use std::num::NonZeroU32;

pub fn text(bytes: &[u8]) -> &str {
    unsafe { std::str::from_utf8_unchecked(bytes) }
}

pub fn checked(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

pub fn letter(code: u32) -> char {
    unsafe { char::from_u32_unchecked(code) }
}

pub fn layout(size: usize) -> Layout {
    unsafe { Layout::from_size_align_unchecked(size, 8) }
}

pub fn count(n: u32) -> NonZeroU32 {
    unsafe { NonZeroU32::new_unchecked(n) }
}

pub fn first(items: &[u8]) -> u8 {
    unsafe { items.first().copied().unwrap_unchecked() }
}

pub fn lookup(map: &std::collections::HashMap<u8, u8>) -> u8 {
    unsafe { map.get(&1).copied().unwrap_unchecked() }
}

pub fn local(bytes: &[u8]) -> &str {
    fn from_utf8(_: &[u8]) -> Option<&str> {
        None
    }
    unsafe { from_utf8(bytes).unwrap_unchecked() }
}

pub fn turbofish(n: u32) -> std::num::NonZero<u32> {
    unsafe { std::num::NonZero::<u32>::new_unchecked(n) }
}

pub fn turbofish_checked(n: u32) -> Option<std::num::NonZero<u32>> {
    std::num::NonZero::<u32>::new(n)
}
