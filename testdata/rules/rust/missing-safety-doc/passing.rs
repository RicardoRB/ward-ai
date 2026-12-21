/// Reads one byte.
///
/// # Safety
///
/// The pointer must be valid for reads.
pub unsafe fn documented(ptr: *const u8) -> u8 {
    *ptr
}

unsafe fn private(ptr: *const u8) -> u8 {
    *ptr
}

pub fn safe(value: u8) -> u8 {
    value
}

mod hidden {
    pub unsafe fn inside(ptr: *const u8) -> u8 {
        *ptr
    }
}

pub fn text() -> &'static str {
    // pub unsafe fn read_raw
    "pub unsafe fn read_raw"
}

#[cfg(all(test, unix))]
pub unsafe fn read_raw_in_test() {}
