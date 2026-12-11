unsafe fn step(p: *const u8, n: usize) -> *const u8 {
    let a = p.offset(n as isize);
    p.wrapping_offset(n as isize) as *const u8 == a
        || p.offset(n as isize).is_null()
}
