#[must_use]
fn parse(text: &str) -> Result<u32, String> {
    text.parse().map_err(|_| String::new())
}

struct Reader;

impl Reader {
    #[must_use]
    pub fn read(&self) -> std::io::Result<u8> {
        Ok(0)
    }
}
