use std::mem;
unsafe fn exchange(a: *mut u32, b: *mut u32) {
    mem::swap(&mut *a, &mut *b);
}
