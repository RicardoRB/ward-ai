fn dangling() -> (*const u32, *mut u64) {
    let a = 4 as *const u32;
    let b = 8usize as *mut u64;
    (a, b)
}
