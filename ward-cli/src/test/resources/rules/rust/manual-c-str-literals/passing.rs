use std::ffi::CStr;

pub fn names(dynamic: &[u8]) -> (&'static CStr, &CStr) {
    let a = c"foo";
    let b = CStr::from_bytes_with_nul(dynamic).unwrap();
    (a, b)
}
