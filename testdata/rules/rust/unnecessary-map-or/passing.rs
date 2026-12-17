fn is_big(value: Option<u32>) -> bool {
    value.is_some_and(|x| x > 3)
}

fn count(value: Option<u32>) -> u32 {
    value.map_or(0, |x| x + 1)
}

fn by_name(value: Option<u32>, fallback: bool) -> bool {
    value.map_or(fallback, |x| x > 3)
}

fn text() -> &'static str {
    "value.map_or(false, |x| x > 3)"
}
// value.map_or(false, |x| x > 3)
