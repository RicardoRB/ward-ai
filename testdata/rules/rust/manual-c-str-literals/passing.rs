pub fn name() -> &'static CStr {
    c"name"
}

pub fn checked() -> Result<&'static CStr, FromBytesWithNulError> {
    CStr::from_bytes_with_nul(b"name\0")
}

pub fn dynamic(bytes: &[u8]) -> &CStr {
    CStr::from_bytes_with_nul(bytes).unwrap()
}

// CStr::from_bytes_with_nul(b"name\0").unwrap()
pub const TEXT: &str = "CStr::from_bytes_with_nul(b\"name\\0\").unwrap()";
