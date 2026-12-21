pub fn first(items: &[Option<u8>]) -> Option<u8> {
    let _ = items.len();
    Some(parse()?)
}

pub fn second() -> Result<u8, Error> {
    return Ok(parse_result()?);
}

pub fn qualified_two_arguments() -> std::result::Result<u8, Error> {
    Ok(parse_result()?)
}

pub fn module_two_arguments() -> core::result::Result<u8, Error> {
    return Ok(parse_result()?);
}
