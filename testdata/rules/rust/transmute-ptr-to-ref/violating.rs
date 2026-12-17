use std::mem::transmute;

fn look<'a>(p: *const u8) -> &'a u8 {
    unsafe { transmute::<*const u8, &'a u8>(p) }
}
