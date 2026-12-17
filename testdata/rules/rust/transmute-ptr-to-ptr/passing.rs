use std::mem::transmute;

fn view(p: *const u8, n: usize) -> (*const u32, *const u8) {
    let a = p.cast::<u32>();
    let b = unsafe { transmute::<usize, *const u8>(n) };
    let text = "transmute::<*const u8, *const u32>(p)";
    // transmute::<*const u8, *const u32>(p)
    let _ = text;
    (a, b)
}
