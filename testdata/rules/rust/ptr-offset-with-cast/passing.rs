unsafe fn step(p: *const u8, n: usize, d: isize) -> *const u8 {
    let a = p.add(n);
    let b = p.offset(d);
    let c = p.offset(n as i64 as isize + 0);
    let e = p.wrapping_add(n);
    let text = "p.offset(n as isize)";
    // p.offset(n as isize)
    let _ = (b, c, e, text);
    a
}
