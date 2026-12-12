pub fn unsigned(offset: i64, delta: i32) -> (usize, u8) {
    let index = offset as usize;
    let byte = delta as u8;
    (index, byte)
}
