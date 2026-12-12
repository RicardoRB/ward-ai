pub fn read(ptr: *const u8) -> u8 {
    // SAFETY: the caller passes a pointer to a live byte.
    unsafe { *ptr }
}

pub fn write(ptr: *mut u8) {
    // SAFETY: the caller owns the byte,
    // and no other reference to it exists.
    unsafe {
        *ptr = 1;
    }
}

pub fn twice(ptr: *const u8) -> u8 {
    // SAFETY: the pointer is valid for reads.
    let first = unsafe { *ptr };
    first
}

pub fn inside(ptr: *const u8) -> u8 {
    unsafe {
        // SAFETY: the pointer is valid.
        *ptr
    }
}

// unsafe { *ptr }
pub const TEXT: &str = "unsafe { *ptr }";

pub fn lowercase(ptr: *const u8) -> u8 {
    // safety: the caller passes a pointer to a live byte.
    unsafe { *ptr }
}
