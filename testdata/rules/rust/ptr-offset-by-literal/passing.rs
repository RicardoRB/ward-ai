unsafe fn step(p: *const u8, n: isize) -> *const u8 {
    let a = p.add(2);
    let b = p.offset(n);
    let c = p.sub(1);
    let text = "p.offset(2)";
    // p.offset(2)
    let _ = (b, c, text);
    a
}
