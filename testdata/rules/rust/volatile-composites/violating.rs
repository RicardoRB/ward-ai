use std::ptr;

struct Pair {
    a: u8,
    b: u8,
}

pub unsafe fn store(p: *mut Pair) {
    ptr::write_volatile(p, Pair { a: 1, b: 2 });
}

pub unsafe fn fill(p: *mut [u8; 4]) {
    ptr::write_volatile(p, [0; 4]);
}
