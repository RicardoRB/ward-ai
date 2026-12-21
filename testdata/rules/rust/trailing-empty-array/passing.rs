#[repr(C)]
struct Header {
    length: u32,
    payload: [u8; 0],
}

struct Middle {
    empty: [u8; 0],
    length: u32,
}

struct Sized {
    length: u32,
    payload: [u8; 4],
}

// struct Comment { length: u32, payload: [u8; 0] }
const TEXT: &str = "struct Text { length: u32, payload: [u8; 0] }";

pub struct PublicMiddle {
    pub empty: [u8; 0],
    pub length: u32,
}
