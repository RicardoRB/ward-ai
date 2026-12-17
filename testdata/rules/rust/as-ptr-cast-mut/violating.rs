fn writable(buffer: &[u8]) -> *mut u8 {
    buffer.as_ptr() as *mut u8
}
