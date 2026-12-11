struct Header {
    length: u32,
    payload: [u8; 0],
}

struct Packet {
    kind: u8,
    tail: [u32; 0],
}
