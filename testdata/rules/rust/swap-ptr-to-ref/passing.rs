use std::mem;
unsafe fn exchange(a: *mut u32, b: *mut u32, mut c: u32, mut d: u32) {
    std::ptr::swap(a, b);
    mem::swap(&mut c, &mut d);
    mem::swap(&mut *a, &mut c);
    let note = "mem::swap(&mut *a, &mut *b)";
    // mem::swap(&mut *a, &mut *b);
    let _ = note;
}
