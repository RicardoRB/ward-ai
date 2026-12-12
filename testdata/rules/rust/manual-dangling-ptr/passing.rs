use std::ptr::NonNull;

fn dangling() -> (NonNull<u32>, *const u8) {
    let a = NonNull::<u32>::dangling();
    let b = 0 as *const u8;
    let c = 1000 as usize;
    let note = "4 as *const u32";
    // 4 as *const u32
    let _ = (c, note);
    (a, b)
}
