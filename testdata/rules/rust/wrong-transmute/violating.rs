use std::mem::transmute;

pub fn float_to_pointer(value: f32) -> *const u8 {
    unsafe { transmute::<f32, *const u8>(value) }
}

pub fn pointer_to_char(pointer: *const u8) -> char {
    unsafe { transmute::<*const u8, char>(pointer) }
}
