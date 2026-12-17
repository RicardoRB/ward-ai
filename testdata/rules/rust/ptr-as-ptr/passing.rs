pub fn convert(ptr: *const u32, items: &[u8]) -> (*const u8, *const u8, *const u32) {
    let bytes = ptr.cast::<u8>();
    let first = items.as_ptr() as *const u8;
    let value = 5u32;
    (bytes, first, &value as *const u32)
}

pub fn text() -> &'static str {
    // ptr as *const u8
    "ptr as *const u8"
}
