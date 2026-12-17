pub fn parse(text: &str) -> Result<u32, std::num::ParseIntError> {
    text.parse()
}

fn private(text: &str) -> Result<u32, ()> {
    text.parse().map_err(|_| ())
}

pub fn empty() -> Result<(), String> {
    Ok(())
}

pub(crate) fn crate_only() -> Result<u8, ()> {
    Ok(1)
}

pub fn text() -> &'static str {
    "pub fn parse() -> Result<u32, ()>"
}
// pub fn parse() -> Result<u32, ()>
