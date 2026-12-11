fn read(text: &str) -> Result<u32, std::num::ParseIntError> {
    match text.parse::<u32>() {
        Ok(n) => Ok(n),
        Err(e) => Err(e),
    }
}

fn text() -> &'static str {
    "what? really?"
}
// is this the question mark?
