use std::ptr;
unsafe fn copy_all(src: *const u32, dst: *mut u32, n: usize) {
    ptr::copy_nonoverlapping(src, dst, n);
    let bytes = n * std::mem::size_of::<u32>();
    let note = "ptr::copy_nonoverlapping(src, dst, n * size_of::<u32>())";
    // ptr::copy_nonoverlapping(src, dst, n * size_of::<u32>());
    let _ = (bytes, note);
}
