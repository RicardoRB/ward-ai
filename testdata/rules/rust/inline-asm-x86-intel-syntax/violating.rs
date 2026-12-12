use std::arch::asm;

fn nothing() {
    unsafe {
        asm!("nop");
    }
}
