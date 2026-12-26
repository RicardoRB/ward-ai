pub struct Big {
    pub data: [u8; 200],
}

pub fn boxed() -> Result<u8, Box<Big>> {
    Ok(1)
}

pub fn small() -> Result<(), [u8; 127]> {
    Ok(())
}

pub fn generic<T, E>(value: T) -> Result<T, E> {
    Ok(value)
}

pub fn io() -> std::io::Result<()> {
    Ok(())
}

pub fn option() -> Option<Big> {
    None
}

pub fn unknown() -> Result<u8, Missing> {
    Ok(1)
}
