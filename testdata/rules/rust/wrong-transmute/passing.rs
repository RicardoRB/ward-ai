use std::mem::transmute;

pub fn bits(value: f32) -> u32 {
    unsafe { transmute::<f32, u32>(value) }
}

pub fn address(pointer: *const u8) -> usize {
    pointer as usize
}

pub fn text() -> &'static str {
    // transmute::<f32, *const u8>(v)
    "transmute::<f32, *const u8>(v)"
}
