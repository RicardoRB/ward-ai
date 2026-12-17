pub fn grow(count: usize) -> Vec<u8> {
    let mut buffer = Vec::with_capacity(count);
    unsafe {
        buffer.set_len(count);
    }
    buffer
}
