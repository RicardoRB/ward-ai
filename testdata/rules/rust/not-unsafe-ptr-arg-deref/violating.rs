pub fn read_first(data: *const u8) -> u8 {
    unsafe { *data }
}

pub extern "C" fn write_first(out: *mut u32, value: u32) {
    unsafe {
        *out = value;
    }
}
