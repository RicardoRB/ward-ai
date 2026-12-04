use std::iter;

pub fn fill(count: usize) -> (Vec<u8>, usize) {
    let a: Vec<u8> = std::iter::repeat(7u8).take(count).collect();
    let b = iter::repeat(vec![1u8]).take(count).count();
    (a, b)
}
