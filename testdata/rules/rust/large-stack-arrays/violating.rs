pub fn buffer() -> usize {
    let big = [0u8; 2_000_000];
    big.len()
}

pub fn wide() -> usize {
    let wide: [u32; 1000000] = [0; 1000000];
    wide.len()
}
