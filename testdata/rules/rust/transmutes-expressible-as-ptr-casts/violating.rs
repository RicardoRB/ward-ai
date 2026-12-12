use std::mem::transmute;

pub fn from_address(address: usize) -> *const u8 {
    unsafe { transmute::<usize, *const u8>(address) }
}

pub fn to_address(pointer: *const u8) -> usize {
    unsafe { transmute::<*const u8, usize>(pointer) }
}

pub fn from_reference(value: &u8) -> *const u8 {
    unsafe { transmute::<&u8, *const u8>(value) }
}
