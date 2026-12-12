use std::mem::transmute;

pub fn from_address(address: usize) -> *const u8 {
    address as *const u8
}

pub fn bits(value: f32) -> u32 {
    unsafe { transmute::<f32, u32>(value) }
}

pub fn text() -> &'static str {
    // transmute::<usize, *const u8>(a)
    "transmute::<usize, *const u8>(a)"
}
