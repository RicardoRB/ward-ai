use std::ffi::c_void;

pub fn same(words: *const u32) -> *const i32 {
    words as *const i32
}

pub fn smaller(words: *const u32) -> *const u8 {
    words as *const u8
}

pub fn bytes(bytes: *const u8) -> *const [u8; 4] {
    bytes as *const [u8; 4]
}

pub fn opaque(raw: *const c_void) -> *const u64 {
    raw as *const u64
}

pub fn constness(bytes: *const u8) -> *mut u8 {
    bytes as *mut u8
}

pub fn address(bytes: *const u8) -> usize {
    bytes as usize
}

pub fn cast_to_same(bytes: *const u8) -> *const i8 {
    bytes.cast::<i8>()
}

pub fn cast_to_smaller(words: *const u32) -> *const u8 {
    words.cast()
}

pub fn cast_to_opaque(words: *const u32) -> *const c_void {
    words.cast()
}

pub fn cast_mutability(bytes: *const u32) -> *mut u32 {
    bytes.cast_mut()
}
