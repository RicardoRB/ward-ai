use std::mem::size_of;

pub fn bits() -> (usize, usize, usize) {
    let a = size_of::<u32>() * 8;
    let b = 8 * size_of::<u64>();
    let c = size_of::<usize>() * 8 + 1;
    (a, b, c)
}
