use std::num::NonZeroU32;

pub fn zeros(count: NonZeroU32) -> u32 {
    count.get().leading_zeros()
}

pub fn split(total: u32, parts: NonZeroU32) -> u32 {
    total / parts.get()
}

pub fn rest(total: u32, parts: NonZeroU32) -> u32 {
    total % parts.get()
}

pub fn power(count: &NonZeroU32) -> bool {
    count.get().is_power_of_two()
}
