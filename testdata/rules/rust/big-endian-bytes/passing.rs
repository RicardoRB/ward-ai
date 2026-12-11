fn encode(value: u32) -> [u8; 4] {
    value.to_le_bytes()
}

fn decode(bytes: [u8; 4]) -> u32 {
    u32::from_le_bytes(bytes)
}

fn text() -> &'static str {
    "value.to_be_bytes()"
}
// value.to_be_bytes()
