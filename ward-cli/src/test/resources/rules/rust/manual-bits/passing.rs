use std::mem::size_of;

pub fn sizes() -> (usize, usize, usize, u32) {
    let a = size_of::<char>() * 8;
    let b = size_of::<u32>() * 4;
    let c = std::mem::size_of::<u16>() * 8;
    let d = u32::BITS;
    (a, b, c, d)
}

pub fn generic<T>() -> usize {
    size_of::<T>() * 8
}
