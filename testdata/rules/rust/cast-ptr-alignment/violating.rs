pub fn read(bytes: *const u8) -> u32 {
    unsafe { *(bytes as *const u32) }
}

pub fn write(bytes: *mut u8) {
    unsafe { *(bytes as *mut u64) = 1 }
}

pub fn half(words: *const u16) -> *const u64 {
    words as *const u64
}

pub fn by_method(bytes: *const u8) -> *const u32 {
    bytes.cast::<u32>()
}

pub fn inferred(words: *const u16) -> *const u64 {
    words.cast()
}
