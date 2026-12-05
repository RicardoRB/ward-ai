pub fn first() -> Result<(), ()> {
    Ok(())
}

/// Documented.
pub fn second() -> Result<(), ()> {
    Ok(())
}

/// Documented.
///
/// # errors
pub fn third() -> Result<(), ()> {
    Ok(())
}

pub fn fourth() -> std::io::Result<()> {
    Ok(())
}

pub struct Holder;

impl Holder {
    pub fn fifth(&self) -> Result<(), ()> {
        Ok(())
    }
}

pub trait Source {
    fn sixth(&self) -> Result<(), ()>;

    fn seventh(&self) -> Result<(), ()> {
        Ok(())
    }
}

pub unsafe fn eighth() -> Result<(), ()> {
    Ok(())
}

pub async fn ninth() -> Result<(), ()> {
    Ok(())
}

pub mod nested {
    pub fn tenth() -> Result<(), ()> {
        Ok(())
    }
}
