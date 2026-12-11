pub fn parse(text: &str) -> Result<u32, ()> {
    text.parse().map_err(|_| ())
}

pub struct Reader;

impl Reader {
    pub fn read(&self) -> Result<u8, ()> {
        Ok(1)
    }
}
