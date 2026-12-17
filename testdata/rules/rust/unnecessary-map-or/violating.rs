fn is_big(value: Option<u32>) -> bool {
    value.map_or(false, |x| x > 3)
}

fn ok_or_none(value: Option<u32>) -> bool {
    value.map_or(true, |x| x > 3)
}
