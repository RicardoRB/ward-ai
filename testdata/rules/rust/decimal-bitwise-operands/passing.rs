fn masks(value: u32, other: u32) -> u32 {
    let low = value & 0xff;
    let flag = value | 1;
    let both = value & other;
    let sum = value + 255;
    low + flag + both + sum
}

// value & 255 in a comment
const NOTE: &str = "value & 255";
