use std::iter;

pub fn fill(count: usize) -> Vec<u8> {
    let a: Vec<u8> = iter::repeat_n(7u8, count).collect();
    let b: Vec<u8> = iter::repeat_with(|| 1u8).take(count).collect();
    let c: Vec<u8> = iter::repeat(7u8).skip(1).take(count).collect();
    let d: Vec<u8> = a.iter().chain(b.iter()).chain(c.iter()).copied().take(count).collect();
    d
}
