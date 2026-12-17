/// Reads one byte.
///
/// # Safety
///
/// The pointer must be valid for reads.
pub unsafe fn read(ptr: *const u8) -> u8 {
    *ptr
}

/// Adds one.
pub fn add(value: u8) -> u8 {
    value + 1
}

pub fn text() -> &'static str {
    // # Safety
    "# Safety"
}
