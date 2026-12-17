use std::arch::asm;

fn nothing() {
    unsafe {
        asm!("nop");
    }
}

fn intel() {
    unsafe {
        asm!("nop", options(nomem));
    }
}

fn text() -> &'static str {
    "asm!(\"nop\", options(att_syntax))"
}
// asm!("nop", options(att_syntax))
