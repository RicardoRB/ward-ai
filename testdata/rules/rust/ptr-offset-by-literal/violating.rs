unsafe fn step(p: *const u8) -> *const u8 {
    let a = p.offset(2);
    let b = p.wrapping_offset(-1);
    if a == b { p } else { a }
}
