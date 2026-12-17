fn encode(value: u32) -> [u8; 4] {
    value.to_be_bytes()
}

fn decode(bytes: [u8; 4]) -> u32 {
    u32::from_be_bytes(bytes)
}

fn text() -> &'static str {
    "value.to_le_bytes()"
}
// value.to_le_bytes()
