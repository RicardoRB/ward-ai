fn read(text: &str) -> Result<u32, std::num::ParseIntError> {
    let n = text.parse::<u32>()?;
    Ok(n)
}

fn chained(text: &str) -> Option<char> {
    text.chars().next()?.to_uppercase().next()
}
