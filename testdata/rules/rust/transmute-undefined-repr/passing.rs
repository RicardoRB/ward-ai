use std::mem::transmute;

#[repr(C)]
pub struct Header(u8, u8);

#[repr(transparent)]
pub struct Wrapped(u32);

pub fn header(parts: Header) -> u16 {
    unsafe { transmute::<Header, u16>(parts) }
}

pub fn wrapped(value: Wrapped) -> u32 {
    unsafe { transmute::<Wrapped, u32>(value) }
}

pub fn bits(value: f32) -> u32 {
    unsafe { transmute::<f32, u32>(value) }
}

pub fn bytes(value: u32) -> [u8; 4] {
    unsafe { transmute::<u32, [u8; 4]>(value) }
}

pub fn boxed(value: Box<u8>) -> *mut u8 {
    unsafe { transmute::<Box<u8>, *mut u8>(value) }
}

pub fn optional(value: Option<&u8>) -> *const u8 {
    unsafe { transmute::<Option<&u8>, *const u8>(value) }
}

pub fn same(value: (u8, u8)) -> (u8, u8) {
    unsafe { transmute::<(u8, u8), (u8, u8)>(value) }
}

pub fn copied<T, U>(value: T) -> U {
    unsafe { std::mem::transmute_copy(&value) }
}

pub fn generic<T, U>(value: T) -> U {
    unsafe { transmute::<T, U>(value) }
}
