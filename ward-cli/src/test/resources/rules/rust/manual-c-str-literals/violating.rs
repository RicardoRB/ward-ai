use std::ffi::{CStr, FromBytesWithNulError};

pub fn names() -> (&'static CStr, &'static CStr, &'static CStr, Result<&'static CStr, FromBytesWithNulError>) {
    let a = CStr::from_bytes_with_nul(b"foo\0").unwrap();
    let b = CStr::from_bytes_with_nul(b"bar\0").expect("static");
    let c = unsafe { CStr::from_bytes_with_nul_unchecked(b"baz\0") };
    let d = CStr::from_bytes_with_nul(b"qux\0");
    (a, b, c, d)
}
