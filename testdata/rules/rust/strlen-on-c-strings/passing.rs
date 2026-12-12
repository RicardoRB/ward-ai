use std::ffi::CString;

fn length(text: &CString, raw: *const i8) -> usize {
    let a = text.as_bytes().len();
    let b = unsafe { libc::strlen(raw) };
    let c = unsafe { libc::strnlen(text.as_ptr(), 4) };
    let literal = "libc::strlen(text.as_ptr())";
    // libc::strlen(text.as_ptr())
    let _ = literal;
    a + b + c
}
