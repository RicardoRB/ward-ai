use std::mem::transmute;

pub fn same(value: u32) -> u32 {
    unsafe { transmute::<u32, u32>(value) }
}
