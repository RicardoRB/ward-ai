use std::arch::asm;

pub fn integer_in(x: u64) {
    unsafe {
        asm!("nop", in(reg) x, options(nomem));
    }
}

pub fn address_as_integer(p: *const u8) {
    unsafe {
        asm!("nop", in(reg) p as usize, options(nomem));
    }
}

pub fn memory_allowed(p: *const u8) {
    unsafe {
        asm!("nop", in(reg) p, options(nostack));
    }
}

pub fn no_operands() {
    unsafe {
        asm!("nop", options(nomem));
    }
}
