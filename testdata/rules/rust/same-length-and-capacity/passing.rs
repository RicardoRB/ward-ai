pub unsafe fn rebuild(ptr: *mut u8, len: usize, cap: usize) -> Vec<u8> {
    let text = "Vec::from_raw_parts(ptr, n, n)";
    // Vec::from_raw_parts(ptr, n, n)
    let _ = text;
    unsafe { Vec::from_raw_parts(ptr, len, cap) }
}
