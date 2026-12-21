pub fn first(items: &[Option<u8>]) -> Option<u8> {
    let _ = items.len();
    Some(parse()?)
}

pub fn second() -> Result<u8, Error> {
    return Ok(parse_result()?);
}
