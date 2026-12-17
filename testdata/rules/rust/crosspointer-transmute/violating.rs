unsafe fn casts(a: usize, b: &u8) {
    let _ = std::mem::transmute::<usize, *const usize>(a);
    let _ = std::mem::transmute::<u8, &u8>(1);
    let _ = std::mem::transmute::<*mut u8, u8>(std::ptr::null_mut());
    let _ = std::mem::transmute::<&u8, u8>(b);
}
