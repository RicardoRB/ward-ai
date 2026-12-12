pub fn total() -> u32 {
    let sum: u32 = [1u32, 2, 3].iter().sum();
    sum
}

pub fn owned() -> Vec<u32> {
    let items = vec![1, 2, 3];
    items
}

pub fn text() -> &'static str {
    // vec![1, 2, 3].len()
    "vec![1, 2, 3].len()"
}
