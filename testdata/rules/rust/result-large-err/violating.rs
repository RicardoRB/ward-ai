pub struct Big {
    pub data: [u8; 200],
}

pub fn run() -> Result<u8, Big> {
    Ok(1)
}

pub fn raw() -> Result<(), [u8; 128]> {
    Ok(())
}

pub struct Runner;

impl Runner {
    pub fn go(&self) -> Result<u8, Big> {
        Ok(1)
    }
}
