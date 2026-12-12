pub fn arrays(pair: (u32, u32), triple: (u8, u8, u8)) -> ([u32; 2], [u8; 3]) {
    ([pair.0, pair.1], [triple.0, triple.1, triple.2])
}
