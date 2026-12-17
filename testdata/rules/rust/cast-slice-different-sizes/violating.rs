pub fn view(items: *const [u8]) -> *const [u32] {
    items as *const [u32]
}

pub fn view_ref(items: &[u16]) -> *const [u64] {
    items as *const [u16] as *const [u64]
}

pub fn shrink(items: *mut [u64]) -> *mut [u8] {
    items as *mut [u8]
}
