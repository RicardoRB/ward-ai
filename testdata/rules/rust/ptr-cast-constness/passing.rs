pub fn flip(a: *const u32, b: *mut u32) -> (*mut u32, *const u32, *mut u32) {
    let text = "a as *mut _";
    // a as *mut _
    let _ = text;
    let mut local = 5u32;
    (a.cast_mut(), b.cast_const(), &mut local as *mut _)
}
