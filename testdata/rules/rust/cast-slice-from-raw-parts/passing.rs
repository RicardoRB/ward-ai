unsafe fn view(ptr: *const u8, len: usize) -> *const [u8] {
    std::ptr::slice_from_raw_parts(ptr, len)
}
unsafe fn first(ptr: *const u8, len: usize) -> *const u8 {
    std::slice::from_raw_parts(ptr, len).as_ptr()
}
unsafe fn borrow<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    std::slice::from_raw_parts(ptr, len)
}

// std::slice::from_raw_parts(ptr, len) as *const [u8] in a comment
const NOTE: &str = "std::slice::from_raw_parts(ptr, len) as *const [u8]";
