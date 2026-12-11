fn pointers(value: &mut u32) -> (*const u32, *mut u32) {
    let a = 1u32;
    (&raw const a, &raw mut *value)
}

fn cast(value: *const u32) -> *const u8 {
    value as *const u8
}

fn text() -> &'static str {
    "&a as *const u32"
}
// &a as *const u32
