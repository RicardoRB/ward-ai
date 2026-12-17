use std::ptr;
unsafe fn copy_all(src: *const u32, dst: *mut u32, n: usize) {
    ptr::copy_nonoverlapping(src, dst, n * std::mem::size_of::<u32>());
}
unsafe fn view<'a>(data: *const u32, n: usize) -> &'a [u32] {
    std::slice::from_raw_parts(data, n * std::mem::size_of::<u32>())
}
