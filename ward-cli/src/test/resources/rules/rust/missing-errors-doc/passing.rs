/// Documented.
///
/// # Errors
///
/// Never fails.
pub fn first() -> Result<(), ()> {
    Ok(())
}

/// Documented.
///
/// ## Errors
pub fn second() -> Result<(), ()> {
    Ok(())
}

pub fn third() -> Option<u8> {
    None
}

fn fourth() -> Result<(), ()> {
    Ok(())
}

#[doc(hidden)]
pub fn fifth() -> Result<(), ()> {
    Ok(())
}

pub fn sixth() -> Box<Result<u8, ()>> {
    Box::new(Ok(1))
}

pub struct Holder;

impl Holder {
    fn seventh(&self) -> Result<(), ()> {
        Ok(())
    }
}

pub trait Source {
    /// Documented.
    ///
    /// # Errors
    fn eighth(&self) -> Result<(), ()>;
}

impl Source for Holder {
    fn eighth(&self) -> Result<(), ()> {
        Ok(())
    }
}
