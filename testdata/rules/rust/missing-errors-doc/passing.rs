/// Opens the path.
///
/// # Errors
///
/// Fails when the path is empty.
pub fn documented(path: &str) -> Result<u8, String> {
    Ok(path.len() as u8)
}

fn private() -> Result<u8, String> {
    Ok(1)
}

pub fn plain() -> u8 {
    1
}

pub struct Handle;

impl Clone for Handle {
    fn clone(&self) -> Self {
        Handle
    }
}

impl std::str::FromStr for Handle {
    type Err = String;

    fn from_str(_text: &str) -> Result<Self, String> {
        Ok(Handle)
    }
}

pub fn text() -> &'static str {
    // pub fn open() -> Result<u8, String>
    "pub fn open() -> Result<u8, String>"
}

#[cfg(all(test, unix))]
pub fn open_in_test() -> Result<u8, String> {
    Ok(1)
}

#[tokio::test]
pub fn opens_in_an_async_test() -> Result<u8, String> {
    Ok(1)
}
