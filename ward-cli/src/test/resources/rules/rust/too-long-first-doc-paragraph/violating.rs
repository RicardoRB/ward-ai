/// This first paragraph is long. It goes on and on without a break, with many words, so that it passes the limit of two hundred characters that the lint looks at, and then it keeps going a little longer to be safe.
///
/// Second paragraph.
pub struct First;

/// This first paragraph is long. It goes on and on without a break, with many words, so that it passes the limit of two hundred characters that the lint looks at, and then it keeps going a little longer to be safe.
///
/// # Heading
pub fn second() {}

pub mod nested {
    /// This first paragraph is long. It goes on and on without a break, with many words, so that it passes the limit of two hundred characters that the lint looks at, and then it keeps going a little longer to be safe.
    ///
    /// Second paragraph.
    pub fn third() {}
}
