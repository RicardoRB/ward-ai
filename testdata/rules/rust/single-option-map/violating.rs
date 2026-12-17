pub fn double(value: Option<u32>) -> Option<u32> {
    value.map(|v| v * 2)
}
