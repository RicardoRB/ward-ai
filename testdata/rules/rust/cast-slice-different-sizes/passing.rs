pub fn same_size(items: *const [u8]) -> *const [i8] {
    items as *const [i8]
}

pub fn same_ref(items: &[u32]) -> *const [i32] {
    items as *const [i32]
}

pub fn to_element(items: *const [u8]) -> *const u8 {
    items as *const u8
}

pub fn array_view(items: *const [u8; 4]) -> *const [u8] {
    items as *const [u8]
}
