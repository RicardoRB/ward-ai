#[repr(C, packed)]
struct Header {
    kind: u8,
    size: u32,
}

#[repr(C)]
struct Plain {
    kind: u8,
}

fn text() -> &'static str {
    "#[repr(packed)]"
}
// #[repr(packed)]
