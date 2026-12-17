fn pointers(value: &mut u32) -> (*const u32, *mut u32) {
    let a = 1u32;
    (&a as *const u32, &mut *value as *mut u32)
}
