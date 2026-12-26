pub unsafe fn bytes(pointer: *const u8) -> *const u8 {
    unsafe { pointer.add(1) }
}

pub unsafe fn generic<T>(pointer: *const T) -> *const T {
    unsafe { pointer.add(1) }
}

pub unsafe fn words(pointer: *mut u64) -> *mut u64 {
    unsafe { pointer.offset(2) }
}

pub fn unknown(pointer: *const Missing) -> *const Missing {
    pointer.wrapping_add(1)
}
