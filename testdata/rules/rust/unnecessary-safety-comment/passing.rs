fn read(ptr: *const u8) -> u8 {
    // SAFETY: the caller keeps the pointer valid
    unsafe { *ptr }
}
unsafe fn raw(ptr: *const u8) -> u8 {
    // SAFETY: the function contract
    *ptr
}
fn inside(ptr: *const u8) -> u8 {
    unsafe {
        // SAFETY: valid pointer
        let value = *ptr;
        value
    }
}
/// SAFETY: written as a doc comment
fn documented() {}
// a SAFETY: mention that does not start the comment
fn note() {}
// SAFETY: a macro may expand to unsafe code
fn expand() {
    helper!();
}
const NOTE: &str = "// SAFETY: in a string";
