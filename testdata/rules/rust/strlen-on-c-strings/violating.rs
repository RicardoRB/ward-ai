use std::ffi::CString;

fn length(text: &CString) -> usize {
    unsafe { libc::strlen(text.as_ptr()) }
}
