use std::mem::transmute;

fn view(p: *const u8) -> *const u32 {
    unsafe { transmute::<*const u8, *const u32>(p) }
}
