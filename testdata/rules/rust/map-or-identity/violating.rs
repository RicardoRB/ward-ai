fn pick(value: Option<u32>) -> u32 {
    value.map_or(0, |v| v)
}
