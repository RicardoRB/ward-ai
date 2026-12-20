struct Header {
    length: u32,
    payload: [u8; 0],
}

struct Packet {
    kind: u8,
    tail: [u32; 0],
}

struct NoComma {
    length: u32,
    tail: [u8; 0]
}

enum Message {
    Data { length: u32, bytes: [u8; 0] },
    Empty,
}

#[derive(Debug)]
struct Derived {
    length: u32,
    payload: [u8; 0],
}

pub struct Public {
    pub length: u32,
    pub(crate) payload: [u8; 0],
}
