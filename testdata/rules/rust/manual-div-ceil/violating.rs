pub fn pages(len: usize, size: usize) -> usize {
    (len + size - 1) / size
}

pub fn pages_again(len: usize, size: usize) -> usize {
    (len + (size - 1)) / size
}
