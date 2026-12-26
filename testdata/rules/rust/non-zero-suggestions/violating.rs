use std::num::{NonZeroU32, NonZeroU8};

pub fn widen(x: u64, y: NonZeroU32) -> u64 {
    let q = x / u64::from(y.get());
    let r = x % u64::from(y.get());
    q + r
}

pub fn same(y: NonZeroU32) -> u32 {
    u32::from(y.get())
}

pub fn small(y: NonZeroU8) -> u16 {
    u16::from(y.get())
}

pub fn cast_widen(y: NonZeroU32) -> u64 {
    y.get() as u64
}

pub fn cast_same(y: NonZeroU8) -> u8 {
    y.get() as u8
}
