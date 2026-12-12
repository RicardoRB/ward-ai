fn masks(value: u32) -> u32 {
    let low = value & 255;
    let high = 4080 | value;
    let mut flags = value ^ 1000;
    flags &= 65280;
    low + high + flags
}
