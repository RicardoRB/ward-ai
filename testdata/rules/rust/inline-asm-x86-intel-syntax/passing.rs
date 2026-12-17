use std::arch::asm;

fn nothing() {
    unsafe {
        asm!("nop", options(att_syntax));
    }
}

fn text() -> &'static str {
    "asm!(\"nop\")"
}
// asm!("nop")
