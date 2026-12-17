fn zeroes(count: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(count);
    data.resize(count, 0);
    data
}

fn typed(size: usize) -> Vec<u32> {
    let mut cells = Vec::with_capacity(size);
    cells.resize(size, 0u32);
    cells
}
