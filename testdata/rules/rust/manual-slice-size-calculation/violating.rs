use std::mem::size_of;

fn bytes(values: &[u32]) -> (usize, usize) {
    let a = values.len() * size_of::<u32>();
    let b = std::mem::size_of::<u32>() * values.len();
    (a, b)
}
