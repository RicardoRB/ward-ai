pub fn double(value: Option<u32>, factor: u32) -> Option<u32> {
    value.map(|v| v * factor)
}

pub fn flag(value: Option<u32>) -> Option<u32> {
    let text = "value.map(|v| v)";
    // value.map(|v| v)
    let _ = text;
    value.map(|v| v + 1).filter(|v| *v > 1)
}

pub fn plain(value: u32) -> u32 {
    value.pow(2)
}
