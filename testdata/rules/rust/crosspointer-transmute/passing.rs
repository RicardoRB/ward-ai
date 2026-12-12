unsafe fn casts(a: usize, b: &u8) {
    let _ = std::mem::transmute::<usize, *const u8>(a);
    let _ = std::mem::transmute::<*const u8, usize>(std::ptr::null());
    let _ = std::mem::transmute::<u32, f32>(1);
    let _ = std::mem::transmute::<&u8, &u16>(b);
}

// transmute::<usize, *const usize> in a comment
const NOTE: &str = "transmute::<usize, *const usize>";
