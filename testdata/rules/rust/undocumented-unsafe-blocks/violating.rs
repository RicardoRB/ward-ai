pub fn read(ptr: *const u8) -> u8 {
    unsafe { *ptr }
}

pub fn write(ptr: *mut u8) {
    // an ordinary comment explains nothing
    unsafe {
        *ptr = 1;
    }
}

pub fn twice(ptr: *const u8) -> u8 {
    let first = unsafe { *ptr };
    first
}
