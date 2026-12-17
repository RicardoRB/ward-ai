unsafe fn view(ptr: *const u8, len: usize) -> *const [u8] {
    std::slice::from_raw_parts(ptr, len) as *const [u8]
}
unsafe fn view_mut(ptr: *mut u8, len: usize) -> *mut [u8] {
    core::slice::from_raw_parts_mut(ptr, len) as *mut [u8]
}
