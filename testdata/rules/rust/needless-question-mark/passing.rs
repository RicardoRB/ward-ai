pub fn first() -> Option<u8> {
    let value = Some(parse()?);
    value
}

pub fn second() -> Result<u8, Error> {
    let value = parse_result()?;
    Ok(value + 1)
}

pub fn third() -> Option<u8> {
    Some(parse()? + 1)
}

// Some(parse()?)
pub const TEXT: &str = "Some(parse()?)";

pub fn convert(text: &str) -> Result<Parsed> {
    Ok(Parsed::new(text)?)
}
