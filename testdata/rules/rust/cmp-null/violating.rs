use std::ptr;

fn empty(p: *const u8, q: *mut u8) -> bool {
    p == ptr::null() || q != std::ptr::null_mut()
}

fn reversed(p: *const u8) -> bool {
    ptr::null() == p
}
