pub fn pages(len: usize, size: usize) -> usize {
    len.div_ceil(size)
}

pub fn halves(len: usize) -> usize {
    (len + 1) / 2
}

pub fn other(len: usize, size: usize) -> usize {
    (len + size - 2) / size
}

// (len + size - 1) / size
pub fn described() -> &'static str {
    "(len + size - 1) / size"
}
