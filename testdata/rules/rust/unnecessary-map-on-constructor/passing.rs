fn doubled(value: Option<u32>) -> Option<u32> {
    value.map(|x| x * 2)
}

fn direct() -> Option<u32> {
    Some(4 * 2)
}

fn ok_err() -> Result<u32, u32> {
    Ok(4).map_err(|e: u32| e + 1)
}

fn text() -> &'static str {
    "Some(4).map(|x| x * 2)"
}
// Some(4).map(|x| x * 2)
