use std::mem::transmute;
use std::ptr;

fn nothing(pointer: *const u8) {
    let a: &u8 = unsafe { transmute(pointer) };
    let b = ptr::null::<u8>();
    let c = 0 as *const u8;
    let text = "transmute(0 as *const u8)";
    // transmute(0 as *const u8)
    let _ = (a, b, c, text);
}
