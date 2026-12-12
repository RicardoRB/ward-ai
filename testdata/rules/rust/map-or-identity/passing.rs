fn pick(value: Option<u32>) -> u32 {
    let doubled = value.map_or(0, |v| v * 2);
    let note = "value.map_or(0, |v| v)";
    // value.map_or(0, |v| v)
    let _ = (doubled, note);
    value.unwrap_or(0)
}
