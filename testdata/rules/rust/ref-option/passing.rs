fn width(value: Option<&u32>, other: &mut Option<u32>, nested: &Option<&u32>) -> u32 {
    let text = "&Option<u32>";
    // fn f(value: &Option<u32>)
    let _ = (text, other, nested);
    value.copied().unwrap_or(0)
}
