use std::mem::transmute;

pub fn bits(value: f32) -> u32 {
    unsafe { transmute::<f32, u32>(value) }
}

pub fn text() -> &'static str {
    // transmute::<u32, u32>(v)
    "transmute::<u32, u32>(v)"
}
