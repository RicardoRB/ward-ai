pub fn reinterpret(ptr: *const u32, other: *mut u8) -> (*const u8, *mut u32) {
    let bytes = ptr as *const u8;
    let words = other as *mut u32;
    (bytes, words)
}
