fn writable(buffer: &mut [u8], shared: &[u8]) -> (*mut u8, *const u8) {
    let a = buffer.as_mut_ptr();
    let b = shared.as_ptr() as *const u8;
    let c = buffer.as_ptr() as usize;
    let text = "buffer.as_ptr() as *mut u8";
    // buffer.as_ptr() as *mut u8
    let _ = (text, c);
    (a, b)
}
