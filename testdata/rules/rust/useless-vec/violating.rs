pub fn total() -> u32 {
    let sum: u32 = (&vec![1u32, 2, 3]).iter().sum();
    sum
}

pub fn count() -> usize {
    vec![1, 2, 3].len()
}
