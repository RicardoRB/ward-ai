use std::mem::transmute;

fn look<'a>(p: *const u8, n: usize) -> (&'a u8, *const u8) {
    let a = unsafe { &*p };
    let b = unsafe { transmute::<usize, *const u8>(n) };
    let text = "transmute::<*const u8, &u8>(p)";
    // transmute::<*const u8, &u8>(p)
    let _ = text;
    (a, b)
}
