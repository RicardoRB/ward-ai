/// Documented.
pub fn documented() {}

/// Documented with an attribute.
#[derive(Debug)]
pub struct Visible;

fn private() {}

pub(crate) fn crate_visible() {}

pub use self::documented as alias;

// pub fn commented() {}

/// The text.
pub const TEXT: &str = "pub fn text() {}";
