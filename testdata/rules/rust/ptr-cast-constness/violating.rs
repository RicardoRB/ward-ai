pub fn flip(a: *const u32, b: *mut u32) -> (*mut u32, *const u32) {
    (a as *mut _, b as *const _)
}
