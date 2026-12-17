use std::ptr;

pub unsafe fn store(p: *mut u32) {
    ptr::write_volatile(p, 7);
}

pub unsafe fn load(p: *const u8) -> u8 {
    ptr::read_volatile(p)
}
