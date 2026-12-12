pub unsafe fn rebuild(ptr: *mut u8, n: usize) -> (Vec<u8>, String) {
    unsafe { (Vec::from_raw_parts(ptr, n, n), String::from_raw_parts(ptr, n, n)) }
}
