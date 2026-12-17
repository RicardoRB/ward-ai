use std::arch::asm;

pub fn pointer_in(p: *const u8) {
    unsafe {
        asm!("nop", in(reg) p, options(nomem));
    }
}

pub fn reference_in(r: &mut u32) {
    unsafe {
        asm!("nop", inout(reg) r => _, options(nomem, nostack));
    }
}
