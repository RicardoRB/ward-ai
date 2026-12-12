pub fn name() -> &'static CStr {
    CStr::from_bytes_with_nul(b"name\0").unwrap()
}
