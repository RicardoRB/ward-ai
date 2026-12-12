fn width(value: &Option<u32>) -> u32 {
    value.unwrap_or(0)
}

fn name(items: &[String]) -> &Option<String> {
    &None
}
