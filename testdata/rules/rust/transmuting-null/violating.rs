use std::mem::transmute;
use std::ptr;

fn nothing() {
    let a: &u8 = unsafe { transmute(0 as *const u8) };
    let b: &u8 = unsafe { std::mem::transmute(ptr::null::<u8>()) };
    let c: &mut u8 = unsafe { transmute::<*mut u8, &mut u8>(ptr::null_mut()) };
    let _ = (a, b, c);
}
