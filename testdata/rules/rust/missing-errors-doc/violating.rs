pub fn open(path: &str) -> Result<u8, String> {
    Ok(path.len() as u8)
}

pub fn read() -> std::io::Result<u8> {
    Ok(1)
}
