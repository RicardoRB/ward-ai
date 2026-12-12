pub unsafe fn read_raw(ptr: *const u8) -> u8 {
    *ptr
}

pub struct Buffer;

impl Buffer {
    /// Reads one byte.
    pub unsafe fn byte(&self, ptr: *const u8) -> u8 {
        *ptr
    }
}
