use std::num::{NonZeroI32, NonZeroU32};

pub fn zeros(count: NonZeroU32) -> u32 {
    count.leading_zeros()
}

pub fn split(total: u32, parts: NonZeroU32) -> u32 {
    total / parts
}

pub fn plain(count: NonZeroU32) -> u32 {
    count.get() + 1
}

pub fn ones(count: NonZeroU32) -> u32 {
    count.get().count_ones()
}

pub fn wider(total: u64, parts: NonZeroU32) -> u64 {
    total / u64::from(parts.get())
}

pub fn signed(total: i32, parts: NonZeroI32) -> i32 {
    total / parts.get()
}

pub const fn constant(count: NonZeroU32) -> u32 {
    count.get().leading_zeros()
}

pub struct Counter(u32);

impl Counter {
    pub fn get(&self) -> u32 {
        self.0
    }
}

pub fn own(counter: &Counter) -> u32 {
    counter.get().leading_zeros()
}

pub fn unknown(count: Missing) -> u32 {
    count.get().leading_zeros()
}
