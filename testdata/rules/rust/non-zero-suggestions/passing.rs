use std::num::{NonZeroU32, NonZeroU64};

pub fn kept(x: u64, y: NonZeroU32) -> u64 {
    x / NonZeroU64::from(y).get()
}

pub fn plain(x: u32) -> u64 {
    u64::from(x)
}

pub fn narrowing(y: NonZeroU32) -> u16 {
    u16::try_from(y.get()).unwrap_or(0)
}

pub fn other_get(cell: std::cell::Cell<u32>) -> u64 {
    u64::from(cell.get())
}

pub fn sign_change(y: NonZeroU32) -> i64 {
    i64::from(y.get())
}

pub fn unknown(y: Unknown) -> u64 {
    u64::from(y.get())
}

pub fn cast_narrowing(y: NonZeroU32) -> u16 {
    y.get() as u16
}

pub fn cast_sign(y: NonZeroU32) -> i64 {
    y.get() as i64
}

pub fn cast_other(cell: std::cell::Cell<u32>) -> u64 {
    cell.get() as u64
}
